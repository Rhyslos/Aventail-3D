//! What is drawn over a model or a texture: one shared *mark* ([decision 0372](../../../docs/decisions/0372-marks-seen-on-any-model.md)).
//!
//! A line or a dot in one flat colour disappears on some model, whatever
//! its colour: the selection's red on a grey as light, white on white. So
//! every mark has a thin dark rim round it. Where the mark is as light as
//! what is behind it, the rim lies between the two; where the rim is, the
//! mark isn't. One of the two always stands out at least 3 to 1.
//!
//! How wide and how dark a rim is, is said here and nowhere else, for the
//! marks the interface draws (`Marks`) and for those the renderer does
//! (the selection, seams, edges and points: the app hands it [`rim`] and
//! [`LIGHT_LEFT`]). What else tells marks apart, such as a kind of line,
//! has its place here too.

use crate::theme;
use egui::{Align2, Color32, FontId, Id, Painter, Pos2, Rect, Shape, Stroke, Vec2, vec2};

/// How much of the light behind a rim is left. This is about the most
/// that keeps every mark 3 to 1 from every shade of grey, itself or by its
/// rim (`every_mark_stands_out_on_every_ground`); darker rims look like
/// lines of their own.
pub const LIGHT_LEFT: f32 = 0.18;

/// How far the rim reaches past a line this `width` across, in points:
/// less for a thin line, so that it stays the line's rim and doesn't
/// become the line. Twice as far with High contrast.
pub fn rim(width: f32, contrast: bool) -> f32 {
    let rim = if width < THIN { 1.25 } else { 1.5 };
    if contrast { rim * 2.0 } else { rim }
}

/// Below this width a line counts as thin.
const THIN: f32 = 1.75;

/// A rim's colour. The interface mixes colours as the screen's numbers,
/// not as light, so black goes over them less strongly for as much.
pub(crate) fn dark() -> Color32 {
    let share = 1.0 - LIGHT_LEFT.powf(1.0 / 2.2);
    Color32::from_black_alpha((share * 255.0).round() as u8)
}

fn contrast_id() -> Id {
    Id::new("marks_high_contrast")
}

/// Whether marks are drawn with High contrast (Settings) from now on.
pub(crate) fn set_contrast(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(contrast_id(), on));
}

/// Marks to be drawn over a picture, all together: first every rim, then
/// every line, so that no mark's rim cuts into another mark.
pub(crate) struct Marks {
    contrast: bool,
    rims: Vec<Shape>,
    shapes: Vec<Shape>,
    letters: Vec<(Pos2, &'static str, Color32)>,
}

impl Marks {
    /// None yet, for a painter of `ctx`.
    pub(crate) fn new(ctx: &egui::Context) -> Self {
        Self {
            contrast: ctx.data(|d| d.get_temp(contrast_id()).unwrap_or(false)),
            rims: Vec::new(),
            shapes: Vec::new(),
            letters: Vec::new(),
        }
    }

    /// The stroke of the rim round a line drawn with `stroke`.
    fn rim(&self, stroke: Stroke) -> Stroke {
        let past = rim(stroke.width, self.contrast);
        Stroke::new(stroke.width + 2.0 * past, dark())
    }

    /// A line through `points`.
    pub(crate) fn line(&mut self, points: Vec<Pos2>, stroke: Stroke) {
        self.rims
            .push(Shape::line(points.clone(), self.rim(stroke)));
        self.shapes.push(Shape::line(points, stroke));
    }

    /// A line through `points` and back to the first.
    pub(crate) fn ring(&mut self, points: Vec<Pos2>, stroke: Stroke) {
        self.rims
            .push(Shape::closed_line(points.clone(), self.rim(stroke)));
        self.shapes.push(Shape::closed_line(points, stroke));
    }

    /// A line through `points` in dashes, `dash` long and as far apart.
    pub(crate) fn dashes(&mut self, points: &[Pos2], stroke: Stroke, dash: f32) {
        let rim = self.rim(stroke);
        self.rims
            .extend(Shape::dashed_line(points, rim, dash, dash));
        self.shapes
            .extend(Shape::dashed_line(points, stroke, dash, dash));
    }

    /// A circle.
    pub(crate) fn circle(&mut self, centre: Pos2, radius: f32, stroke: Stroke) {
        self.rims
            .push(Shape::circle_stroke(centre, radius, self.rim(stroke)));
        self.shapes
            .push(Shape::circle_stroke(centre, radius, stroke));
    }

    /// A filled shape with its corners at `points`, none of them hollow,
    /// edged with `stroke`.
    pub(crate) fn filled(&mut self, points: Vec<Pos2>, fill: Color32, stroke: Stroke) {
        self.rims
            .push(Shape::closed_line(points.clone(), self.rim(stroke)));
        self.shapes
            .push(Shape::convex_polygon(points, fill, stroke));
    }

    /// An upright rectangle, likewise.
    pub(crate) fn area(&mut self, area: Rect, fill: Color32, stroke: Stroke) {
        let corners = vec![
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
        ];
        self.filled(corners, fill, stroke);
    }

    /// A filled dot edged with `stroke`.
    pub(crate) fn dot(&mut self, centre: Pos2, radius: f32, fill: Color32, stroke: Stroke) {
        self.rims
            .push(Shape::circle_stroke(centre, radius, self.rim(stroke)));
        self.shapes.push(
            egui::epaint::CircleShape {
                center: centre,
                radius,
                fill,
                stroke,
            }
            .into(),
        );
    }

    /// An axis's letter in the middle of a small plate at `at`, over
    /// everything else.
    pub(crate) fn letter(&mut self, at: Pos2, letter: &'static str, colour: Color32) {
        self.letters.push((at, letter, colour));
    }

    /// Draws them.
    pub(crate) fn paint(self, painter: &Painter) {
        painter.extend(self.rims);
        painter.extend(self.shapes);
        for (at, letter, colour) in self.letters {
            painter.circle_filled(at, LETTER_PLATE, PLATE);
            painter.text(
                at,
                Align2::CENTER_CENTER,
                letter,
                FontId::proportional(12.0),
                lifted(colour),
            );
        }
    }
}

/// The axes' letters, by their number.
pub(crate) const AXES: [&str; 3] = ["X", "Y", "Z"];

/// Half the width of the plate behind a letter, in points.
pub(crate) const LETTER_PLATE: f32 = 7.5;

/// Behind a letter: opaque, as even a trace of a white model would leave
/// it hard to read.
const PLATE: Color32 = Color32::from_rgb(0x20, 0x20, 0x20);

/// An axis's colour as its letter has it: lighter, to be read.
fn lifted(colour: Color32) -> Color32 {
    colour.lerp_to_gamma(Color32::WHITE, 0.3)
}

/// How far a plate reaches past the words on it, across and up.
pub(crate) const PLATE_ROOM: Vec2 = vec2(6.0, 3.0);

/// The plate behind words over a picture: as good as opaque.
pub(crate) fn plate_colour() -> Color32 {
    theme::PANEL.gamma_multiply(0.92)
}

/// Writes `words` over a picture, on a plate, so that they can be read
/// whatever is behind: the words' own rectangle is anchored by `align` at
/// `at`. Gives where the plate is.
pub(crate) fn words(
    painter: &Painter,
    at: Pos2,
    align: Align2,
    words: impl ToString,
    font: FontId,
    colour: Color32,
) -> Rect {
    let galley = painter.layout_no_wrap(words.to_string(), font, colour);
    let area = align.anchor_size(at, galley.size());
    let plate = area.expand2(PLATE_ROOM);
    painter.rect_filled(plate, 4.0, plate_colour());
    painter.galley(area.min, galley, colour);
    plate
}

#[cfg(test)]
mod tests;
