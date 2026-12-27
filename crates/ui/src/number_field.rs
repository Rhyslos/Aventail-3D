//! Every number field in the app: a number to drag or type
//! ([`NumberField`]) and a slider with its number beside it
//! ([`NumberSlider`]).
//!
//! They are egui's `DragValue` and `Slider` with one thing of our own: how
//! typed text is read ([decision 0321](../../../docs/decisions/0321-one-reader-for-typed-numbers.md)).
//! The December 2026 review found "2,5" read as 2, "50cm" as 50 m, and
//! 0.25 typed over 1 m as 1.25 m, because each key was used at once and
//! whatever couldn't be read was left out. Here instead:
//!
//! - the number is used once, when typing ends (Enter, Tab, or a click
//!   elsewhere), not key by key;
//! - a comma is a decimal point ([`read`]);
//! - a length can end in mm, cm, m, km, in or ft, whatever unit the field
//!   shows; other fields take the sign they show ("°", "%", "px");
//! - Esc puts the old number back, and does nothing else ([`take_escape`]);
//! - text that can't be read changes nothing, and the status bar says so
//!   ([`take_note`]).
//!
//! What a field takes comes from the sign it shows (its `suffix`), so a new
//! field needs nothing more. No other file may make egui's own fields: a
//! test below reads the source and says where.

use egui::emath::Numeric;
use egui::{Context, DragValue, Event, Id, Key, Response, Slider, Ui, Widget};
use std::cell::RefCell;
use std::ops::RangeInclusive;

/// Writes a value as the text a field shows.
type Formatter<'a> = Box<dyn 'a + Fn(f64, RangeInclusive<usize>) -> String>;
/// Reads a value from typed text, for a field with a way of its own.
type Parser<'a> = Box<dyn 'a + Fn(&str) -> Option<f64>>;

/// The units a length can be typed in, and how many centimetres each is.
const LENGTHS: [(&str, f64); 6] = [
    ("mm", 0.1),
    ("cm", 1.0),
    ("km", 100_000.0),
    ("m", 100.0),
    ("in", 2.54),
    ("ft", 30.48),
];

/// How many characters of a text that couldn't be read are repeated.
const REPEATED: usize = 16;

/// A typed number: a decimal point or comma, spaces allowed anywhere
/// ("1 000,5"). `None` when it isn't one, or could be read in two ways
/// ("1,000.5").
pub(crate) fn read(text: &str) -> Option<f64> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            ',' => '.',
            '\u{2212}' => '-',
            c => c,
        })
        .collect();
    let allowed = |c: char| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E');
    if !text.chars().all(allowed) || !text.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok().filter(|n: &f64| n.is_finite())
}

/// What a field takes besides digits.
#[derive(Debug, Clone, Default, PartialEq)]
struct Takes {
    /// The sign shown before or after the number ("cm", "°", "px/m").
    sign: String,
    /// Whole numbers only.
    whole: bool,
}

impl Takes {
    /// Centimetres in the unit the field shows, for a length.
    fn length(&self) -> Option<f64> {
        LENGTHS
            .iter()
            .find(|(name, _)| *name == self.sign)
            .map(|(_, cm)| *cm)
    }

    /// The value typed as `text`, in the field's own unit.
    fn read(&self, text: &str) -> Option<f64> {
        let text = text.trim().to_lowercase();
        // A field marked × takes "×2" and "x2" too.
        let text = if self.sign == "×" {
            text.trim_start_matches(['×', 'x'])
        } else {
            &text
        };
        let end = text
            .char_indices()
            .rfind(|(_, c)| c.is_ascii_digit() || matches!(c, '.' | ','))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let (number, unit) = text.split_at(end);
        let unit = unit.trim();
        let value = read(number)?;
        if self.whole && !is_whole(number, value) {
            return None;
        }
        if unit.is_empty() || self.has_sign(unit) {
            return Some(value);
        }
        let shown = self.length()?;
        let (_, typed) = LENGTHS.iter().find(|(name, _)| *name == unit)?;
        Some(value * typed / shown).filter(|v| v.is_finite())
    }

    /// Whether `unit` (in small letters) is the field's own sign, or the
    /// first of it ("%" for "% of its size").
    fn has_sign(&self, unit: &str) -> bool {
        let sign = self.sign.to_lowercase();
        sign == unit
            || sign.split_whitespace().next() == Some(unit)
            || (self.sign == "×" && unit == "x")
    }

    /// Why `text` was left out, and what the field still says.
    fn refusal(&self, text: &str, still: &str) -> String {
        let text = text.trim();
        if text.is_empty() {
            return crate::trf!("Nothing was typed: it is still {}.", still);
        }
        let mut short: String = text.chars().take(REPEATED).collect();
        if short.len() < text.len() {
            short.push('…');
        }
        if self.whole {
            crate::trf!("\"{}\" isn't a whole number: it is still {}.", short, still)
        } else if self.length().is_some() {
            crate::trf!(
                "\"{}\" isn't a length: it is still {}. Lengths can end in mm, cm, m, km, in or ft.",
                short,
                still
            )
        } else {
            crate::trf!("\"{}\" isn't a number here: it is still {}.", short, still)
        }
    }
}

/// Whether `value`, typed as `number`, is a whole number beyond doubt:
/// "1,000" could be a thousand or one.
fn is_whole(number: &str, value: f64) -> bool {
    let decimals = number
        .rsplit_once(['.', ','])
        .map_or(0, |(_, after)| after.trim().len());
    value.fract() == 0.0 && decimals < 3
}

/// How a field shows and reads its number, and what came of it this frame.
#[derive(Default)]
struct Reading<'a> {
    takes: Takes,
    formatter: Option<Formatter<'a>>,
    parser: Option<Parser<'a>>,
    /// The text of the value as it stands, without its sign.
    shown: RefCell<String>,
    /// Typed text that couldn't be read.
    refused: RefCell<Option<String>>,
}

impl Reading<'_> {
    /// The value `text` gives; `None` leaves the field as it is.
    fn parse(&self, ctx: &Context, text: &str) -> Option<f64> {
        if dropped(ctx) {
            return None;
        }
        // Left as it was shown: the value isn't rounded to what is shown.
        if text.trim() == *self.shown.borrow() {
            return None;
        }
        let own = self.parser.as_ref().and_then(|parser| parser(text));
        let value = own.or_else(|| self.takes.read(text));
        if value.is_none() {
            self.refused.replace(Some(text.to_string()));
        }
        value
    }

    /// Says what couldn't be read, and that a number is being typed.
    fn report(&self, ui: &Ui, response: &Response) {
        if let Some(text) = self.refused.take() {
            let still = format!("{}{}", self.shown.borrow(), self.spaced_sign());
            let note = self.takes.refusal(&text, &still);
            ui.ctx().data_mut(|d| d.insert_temp(note_id(), note));
            ui.ctx().request_repaint();
        }
        if response.has_focus() {
            let frame = ui.ctx().cumulative_frame_nr();
            ui.ctx().data_mut(|d| d.insert_temp(typing_id(), frame));
        }
    }

    /// The sign as it reads after a number: "2 m", "30°", "50%".
    fn spaced_sign(&self) -> String {
        let sign = self.takes.sign.as_str();
        match sign.chars().next() {
            None => String::new(),
            Some('°' | '%' | '×') => sign.to_string(),
            Some(_) => format!(" {sign}"),
        }
    }
}

/// What `format` writes with the toolkit's own formatter or the field's.
fn formatted<'r>(
    reading: &'r Reading<'_>,
    ui: &Ui,
) -> impl Fn(f64, RangeInclusive<usize>) -> String + 'r {
    let standard = ui.style().number_formatter.clone();
    move |value, decimals| {
        let text = match &reading.formatter {
            Some(own) => own(value, decimals),
            None => standard.format(value, decimals),
        };
        reading.shown.replace(text.clone());
        text
    }
}

fn note_id() -> Id {
    Id::new("number_field_note")
}

fn dropped_id() -> Id {
    Id::new("number_field_dropped")
}

fn typing_id() -> Id {
    Id::new("number_field_typing")
}

/// What to say about a number that couldn't be read, once.
pub(crate) fn take_note(ctx: &Context) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp(note_id()))
}

/// Whether a number is being typed: a field had the keyboard in the frame
/// before this one, or has it in this one.
fn typing(ctx: &Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(typing_id()))
        .is_some_and(|frame| frame + 1 >= now)
}

/// Ends typing, so the number typed is used this frame: before saving.
pub(crate) fn finish_typing(ctx: &Context) {
    if typing(ctx) {
        ctx.memory_mut(|m| {
            if let Some(field) = m.focused() {
                m.surrender_focus(field);
            }
        });
    }
}

/// Esc while a number is typed puts the old number back and does nothing
/// else (decision 0332): the next Esc does what Esc does there. Called at
/// the start of each frame, before anything looks at keys; the toolkit has
/// let go of the field already, so without this the number typed so far
/// would be used, and Esc would go on to deselect or leave the page.
pub(crate) fn take_escape(ctx: &Context) {
    if !typing(ctx) || !ctx.input(|i| i.key_pressed(Key::Escape)) {
        return;
    }
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            !matches!(
                e,
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                }
            )
        });
    });
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(dropped_id(), frame));
}

/// Whether Esc was pressed in a field this frame, so what was typed is
/// dropped.
fn dropped(ctx: &Context) -> bool {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<u64>(dropped_id())) == Some(now)
}

/// A number to drag sideways, or to click and type.
#[must_use = "add it to a ui"]
pub(crate) struct NumberField<'a> {
    drag: DragValue<'a>,
    reading: Reading<'a>,
    take_keyboard: bool,
}

impl<'a> NumberField<'a> {
    /// A field for `value`.
    pub(crate) fn new<N: Numeric>(value: &'a mut N) -> Self {
        Self {
            drag: DragValue::new(value).update_while_editing(false),
            reading: Reading {
                takes: Takes {
                    whole: N::INTEGRAL,
                    ..Takes::default()
                },
                ..Reading::default()
            },
            take_keyboard: false,
        }
    }

    /// The least and most it can be.
    pub(crate) fn range<N: Numeric>(mut self, range: RangeInclusive<N>) -> Self {
        self.drag = self.drag.range(range);
        self
    }

    /// How much it changes a point dragged.
    pub(crate) fn speed(mut self, speed: impl Into<f64>) -> Self {
        self.drag = self.drag.speed(speed);
        self
    }

    /// The most decimals shown.
    pub(crate) fn max_decimals(mut self, decimals: usize) -> Self {
        self.drag = self.drag.max_decimals(decimals);
        self
    }

    /// Words or a sign before the number.
    pub(crate) fn prefix(mut self, prefix: impl Into<String>) -> Self {
        let prefix = prefix.into();
        if self.reading.takes.sign.is_empty() && prefix.trim() == "×" {
            self.reading.takes.sign = "×".to_string();
        }
        self.drag = self.drag.prefix(prefix);
        self
    }

    /// The sign after the number, which says what can be typed.
    pub(crate) fn suffix(mut self, suffix: impl Into<String>) -> Self {
        let suffix = suffix.into();
        self.reading.takes.sign = suffix.trim().to_string();
        self.drag = self.drag.suffix(suffix);
        self
    }

    /// Shows the number in a way of its own.
    pub(crate) fn custom_formatter(
        mut self,
        formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String,
    ) -> Self {
        self.reading.formatter = Some(Box::new(formatter));
        self
    }

    /// Reads text in a way of its own first (fractions, minutes); what it
    /// doesn't know is read as usual.
    pub(crate) fn custom_parser(mut self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.reading.parser = Some(Box::new(parser));
        self
    }

    /// Takes the keyboard at once, with the old number selected, so what is
    /// typed takes its place.
    pub(crate) fn take_keyboard(mut self, now: bool) -> Self {
        self.take_keyboard = now;
        self
    }
}

impl Widget for NumberField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let reading = &self.reading;
        let ctx = ui.ctx().clone();
        if self.take_keyboard {
            let id = ui.next_auto_id();
            ui.memory_mut(|m| m.request_focus(id));
        }
        let response = self
            .drag
            .custom_formatter(formatted(reading, ui))
            .custom_parser(|text| reading.parse(&ctx, text))
            .ui(ui);
        reading.report(ui, &response);
        response
    }
}

/// A slider with its number beside it, to drag or type.
#[must_use = "add it to a ui"]
pub(crate) struct NumberSlider<'a> {
    slider: Slider<'a>,
    reading: Reading<'a>,
}

impl<'a> NumberSlider<'a> {
    /// A slider for `value` over `range`.
    pub(crate) fn new<N: Numeric>(value: &'a mut N, range: RangeInclusive<N>) -> Self {
        Self {
            slider: Slider::new(value, range).update_while_editing(false),
            reading: Reading {
                takes: Takes {
                    whole: N::INTEGRAL,
                    ..Takes::default()
                },
                ..Reading::default()
            },
        }
    }

    /// The egui slider with one of its own settings changed.
    fn with(mut self, change: impl FnOnce(Slider<'a>) -> Slider<'a>) -> Self {
        self.slider = change(self.slider);
        self
    }

    /// Without its number: words at its ends say it instead.
    pub(crate) fn without_number(self) -> Self {
        self.with(|s| s.show_value(false))
    }

    /// The most decimals shown.
    pub(crate) fn max_decimals(self, decimals: usize) -> Self {
        self.with(|s| s.max_decimals(decimals))
    }

    /// Small values get more of the slider's length.
    pub(crate) fn logarithmic(self, on: bool) -> Self {
        self.with(|s| s.logarithmic(on))
    }

    /// Goes in steps of `step`.
    pub(crate) fn step_by(self, step: f64) -> Self {
        self.with(|s| s.step_by(step))
    }

    /// Whether the number is shown beside it.
    pub(crate) fn show_value(self, on: bool) -> Self {
        self.with(|s| s.show_value(on))
    }

    /// Whether the part before the handle is filled.
    pub(crate) fn trailing_fill(self, on: bool) -> Self {
        self.with(|s| s.trailing_fill(on))
    }

    /// The least value above nothing a logarithmic slider goes to.
    pub(crate) fn smallest_positive(self, value: f64) -> Self {
        self.with(|s| s.smallest_positive(value))
    }

    /// Always this many decimals.
    pub(crate) fn fixed_decimals(self, decimals: usize) -> Self {
        self.with(|s| s.fixed_decimals(decimals))
    }

    /// Words after the number.
    pub(crate) fn text(self, text: impl Into<egui::WidgetText>) -> Self {
        self.with(|s| s.text(text))
    }

    /// The sign after the number, which says what can be typed.
    pub(crate) fn suffix(mut self, suffix: impl Into<String>) -> Self {
        let suffix = suffix.into();
        self.reading.takes.sign = suffix.trim().to_string();
        self.with(|s| s.suffix(suffix))
    }

    /// Shows the number in a way of its own.
    pub(crate) fn custom_formatter(
        mut self,
        formatter: impl 'a + Fn(f64, RangeInclusive<usize>) -> String,
    ) -> Self {
        self.reading.formatter = Some(Box::new(formatter));
        self
    }

    /// Reads text in a way of its own first; what it doesn't know is read
    /// as usual.
    pub(crate) fn custom_parser(mut self, parser: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.reading.parser = Some(Box::new(parser));
        self
    }
}

impl Widget for NumberSlider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let reading = &self.reading;
        let ctx = ui.ctx().clone();
        let response = self
            .slider
            .custom_formatter(formatted(reading, ui))
            .custom_parser(|text| reading.parse(&ctx, text))
            .ui(ui);
        reading.report(ui, &response);
        response
    }
}

/// A colour button. Its list has egui's own number fields, which know only
/// the decimal point: while it is open, a comma typed is one.
pub(crate) fn colour_button(ui: &mut Ui, colour: &mut [u8; 3]) -> Response {
    points_for_commas(ui);
    ui.color_edit_button_srgb(colour)
}

/// [`colour_button`] for a colour with see-through.
pub(crate) fn colour_button_srgba(ui: &mut Ui, colour: &mut egui::Color32) -> Response {
    points_for_commas(ui);
    ui.color_edit_button_srgba(colour)
}

/// [`colour_button`] for a colour as shares, see-through apart.
pub(crate) fn colour_button_rgba(ui: &mut Ui, colour: &mut [f32; 4]) -> Response {
    points_for_commas(ui);
    ui.color_edit_button_rgba_unmultiplied(colour)
}

/// Turns a comma typed this frame into a point if the list of the colour
/// button drawn next is open (it holds nothing but number fields).
fn points_for_commas(ui: &Ui) {
    if egui::Popup::is_id_open(ui.ctx(), ui.auto_id_with("popup")) {
        ui.input_mut(|i| {
            for event in &mut i.events {
                if let Event::Text(text) = event {
                    *text = text.replace(',', ".");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
