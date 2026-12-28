//! What is drawn over the views for a line or a shape that isn't painted yet
//! ([decision 0350](../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! its edge, its box with the handles that size, turn and space it, and a
//! few words beside it. The same in the 3D views and the UV Editor.

use crate::theme;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, vec2};
use glam::{Vec2, Vec3};

/// Where something is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shown {
    /// In the 3D views, at this place in the world.
    World(Vec3),
    /// In the UV Editor, at this place on the texture.
    Uv(Vec2),
    /// In each 3D view, so many points right of its middle and down from it
    /// ([decision 0353](../../../docs/decisions/0353-stencils-and-decals.md)).
    OnView(Vec2),
}

/// How a line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The shape's own edge, or a straight line's middle.
    Thin,
    /// The box round it, dashed.
    Box,
}

/// How a spot is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mark {
    /// Where a line begins, or a polygon's corner.
    Dot,
    /// A handle that sizes: a small square.
    Size,
    /// The handle that turns: a small ring.
    Turn,
    /// The handle at the end of a row: a diamond.
    Row,
}

/// Something drawn over the views.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Sketch {
    pub(crate) lines: Vec<(Vec<Shown>, Look)>,
    /// Each spot, and whether it is lit: under the pointer, or dragged.
    pub(crate) spots: Vec<(Shown, Mark, bool)>,
    /// A few words, beside a place.
    pub(crate) said: Option<(Shown, String)>,
}

/// Half a handle's side.
const HALF: f32 = 4.5;

impl Sketch {
    /// Draws `other` too, over it.
    pub(crate) fn with(mut self, other: Self) -> Self {
        self.lines.extend(other.lines);
        self.spots.extend(other.spots);
        self.said = self.said.or(other.said);
        self
    }

    /// Draws it within `rect`, `at` giving where each place is on screen,
    /// if it is in this view.
    pub(crate) fn paint(&self, painter: &Painter, rect: Rect, at: impl Fn(Shown) -> Option<Pos2>) {
        let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        let shadow = Color32::from_black_alpha(130);
        let light = Color32::from_white_alpha(225);
        for (line, look) in &self.lines {
            let points: Vec<Pos2> = line.iter().filter_map(|p| at(*p)).collect();
            if points.len() < 2 {
                continue;
            }
            match look {
                Look::Thin => {
                    painter.add(Shape::line(points.clone(), Stroke::new(3.0, shadow)));
                    painter.add(Shape::line(points, Stroke::new(1.0, light)));
                }
                Look::Box => {
                    for (width, colour) in [(2.0, shadow), (1.0, light)] {
                        let stroke = Stroke::new(width, colour.gamma_multiply(0.7));
                        painter.extend(Shape::dashed_line(&points, stroke, 4.0, 4.0));
                    }
                }
            }
        }
        let accent = theme::accent(painter.ctx()).colors().fill;
        for (place, mark, lit) in &self.spots {
            let Some(at) = at(*place) else {
                continue;
            };
            let fill = if *lit { accent } else { Color32::WHITE };
            let edge = Stroke::new(1.5, Color32::from_black_alpha(210));
            match mark {
                Mark::Dot => {
                    painter.circle(at, 3.5, fill, edge);
                }
                Mark::Size => {
                    let square = Rect::from_center_size(at, vec2(HALF, HALF) * 2.0);
                    painter.rect(square, 1.0, fill, edge, egui::StrokeKind::Middle);
                }
                Mark::Turn => {
                    painter.circle(at, HALF + 1.0, fill, edge);
                    let dark = Stroke::new(1.0, Color32::from_black_alpha(150));
                    painter.circle_stroke(at, 2.0, dark);
                }
                Mark::Row => {
                    let far = HALF + 2.0;
                    let round = [
                        vec2(0.0, -far),
                        vec2(far, 0.0),
                        vec2(0.0, far),
                        vec2(-far, 0.0),
                    ];
                    let points = round.map(|by| at + by).to_vec();
                    painter.add(Shape::convex_polygon(points, fill, edge));
                }
            }
        }
        if let Some((place, words)) = &self.said
            && let Some(at) = at(*place)
        {
            let at = at + vec2(16.0, 14.0);
            let font = FontId::proportional(13.0);
            let galley = painter.layout_no_wrap(words.clone(), font, theme::TEXT_STRONG);
            let area = Align2::LEFT_TOP.anchor_size(at, galley.size());
            painter.rect_filled(area.expand2(vec2(6.0, 3.0)), 4.0, theme::PALETTE);
            painter.galley(area.min, galley, theme::TEXT_STRONG);
        }
    }
}
