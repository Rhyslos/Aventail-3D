//! Version 123 of the project file ([decision 0350](../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! version 122's, with the clean shapes a stroke laid kept with it
//! (`v65::StrokeV65::figures`): what each was, how it lay on its flat, and
//! the view it was laid through. So they are laid again, as clean, at
//! another texture size.
//!
//! An older app would open such a stroke as one that painted nothing, and
//! lose the shapes on saving, so the version goes up.

use super::v1::Problem;
use crate::limits::Bounded;
use glam::{Mat4, Vec2, Vec3};
use paint::set::FigureRecord;
use paint::{Figure, FigureKind, StrokeRecord, View};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use words::tr;

/// A clean shape as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct FigureV123 {
    /// 0 rectangle, 1 ellipse, 2 polygon.
    pub(crate) kind: u8,
    /// A polygon's corners in its box, -1 to 1 across and down.
    #[serde(default = "Bounded::new", skip_serializing_if = "Bounded::is_empty")]
    pub(crate) corners: Bounded<[f32; 2]>,
    /// The middle of its box, and half its width and height, on its flat.
    pub(crate) centre: [f32; 2],
    pub(crate) half: [f32; 2],
    /// Its turn in radians, how round its corners are and how soft its edge
    /// is.
    pub(crate) turn: f32,
    pub(crate) corner: f32,
    pub(crate) soft: f32,
    /// How many are in a row, and from one to the next.
    pub(crate) copies: u32,
    pub(crate) step: [f32; 2],
    /// The view it was laid through; none for one flat on the texture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) view: Option<ViewV123>,
}

/// A view as stored, in the shape's own space.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct ViewV123 {
    /// From the shape's space to the view, column by column.
    pub(crate) sees: [f32; 16],
    pub(crate) size: [f32; 2],
    pub(crate) eye: [f32; 3],
    pub(crate) forward: [f32; 3],
    /// Whether it looks flat.
    pub(crate) flat: bool,
}

/// The clean shapes `stroke` laid, as stored.
pub(crate) fn figures_of(stroke: &StrokeRecord) -> Bounded<FigureV123> {
    let of = |record: &FigureRecord| {
        let figure = &record.figure;
        let (kind, corners) = match &figure.kind {
            FigureKind::Rectangle => (0, Bounded::new()),
            FigureKind::Ellipse => (1, Bounded::new()),
            FigureKind::Polygon(corners) => (2, corners.iter().map(|c| c.to_array()).collect()),
        };
        FigureV123 {
            kind,
            corners,
            centre: figure.centre.to_array(),
            half: figure.half.to_array(),
            turn: figure.turn,
            corner: figure.corner,
            soft: figure.soft,
            copies: figure.copies,
            step: figure.step.to_array(),
            view: record.view.map(|v| ViewV123 {
                sees: v.view_projection.to_cols_array(),
                size: v.size.to_array(),
                eye: v.eye.to_array(),
                forward: v.forward.to_array(),
                flat: v.flat,
            }),
        }
    };
    stroke.figures.iter().map(of).collect()
}

/// The stored shapes: one of a kind no version so far knows is refused.
/// (Numbers out of range are found with the stroke's own.)
pub(crate) fn figures_from(stored: Bounded<FigureV123>) -> Result<Vec<FigureRecord>, Problem> {
    let from = |f: FigureV123| {
        let kind = match f.kind {
            0 => FigureKind::Rectangle,
            1 => FigureKind::Ellipse,
            2 => {
                let corners = f.corners.into_iter().map(Vec2::from_array).collect();
                FigureKind::Polygon(Arc::new(corners))
            }
            _ => {
                return Err(tr(
                    "it has a painted shape of a kind this version doesn't know (made by a newer \
                     version?)",
                )
                .into());
            }
        };
        Ok(FigureRecord {
            figure: Figure {
                kind,
                centre: f.centre.into(),
                half: f.half.into(),
                turn: f.turn,
                corner: f.corner,
                soft: f.soft,
                copies: f.copies,
                step: f.step.into(),
            },
            view: f.view.map(|v| View {
                view_projection: Mat4::from_cols_array(&v.sees),
                size: v.size.into(),
                eye: Vec3::from_array(v.eye),
                forward: Vec3::from_array(v.forward),
                flat: v.flat,
            }),
        })
    };
    stored.into_iter().map(from).collect()
}
