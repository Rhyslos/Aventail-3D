//! Version 124 of the project file ([decision 0351](../../../../docs/decisions/0351-leaves-that-grow.md)):
//! version 123's, with how the dabs of a stroke grew from it, as leaves from
//! a branch: the brush's own settings for that (in its form,
//! `v122::BrushForm::grow`), and what each dab did
//! (`v65::StrokeV65::sprouts`).
//!
//! An older app would lay such dabs with their middles on the stroke, all
//! pointing along it, so the version goes up; and so does the format of a
//! preset file with such a brush ([`crate::preset`]).

use super::v1::Problem;
use crate::limits::Bounded;
use paint::{Grow, Side, Sprout, StrokeRecord};
use serde::{Deserialize, Serialize};
use words::tr;

/// How a brush's dabs grow from the stroke, as files hold it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BrushGrow {
    /// On which side, by number (`paint::Side::index`).
    pub side: u8,
    /// How far out they lean, in degrees.
    pub lean: f32,
    /// How many lie over the stroke, 0 to 1.
    pub over: f32,
}

impl BrushGrow {
    /// `grow` as stored.
    pub fn of(grow: &Grow) -> Self {
        Self {
            side: grow.side.index(),
            lean: grow.lean,
            over: grow.over,
        }
    }

    /// What is stored, or `None` for a side this version doesn't know. (The
    /// numbers are looked at with the form's own.)
    pub fn grow(&self) -> Option<Grow> {
        Some(Grow {
            side: Side::from_index(self.side)?,
            lean: self.lean,
            over: self.over,
        })
    }
}

/// What each dab of `stroke` did, as stored: nothing when none grew.
pub(crate) fn sprouts_of(stroke: &StrokeRecord) -> Bounded<u8> {
    if stroke.dabs.iter().all(|d| d.sprout == Sprout::None) {
        return Bounded::new();
    }
    stroke.dabs.iter().map(|d| d.sprout.index()).collect()
}

/// What each dab did: one doing what no version so far knows is refused.
pub(crate) fn sprouts_from(stored: &[u8]) -> Result<Vec<Sprout>, Problem> {
    let known = stored.iter().map(|s| Sprout::from_index(*s)).collect();
    let known: Option<Vec<Sprout>> = known;
    known.ok_or_else(|| tr("its painted textures are damaged").into())
}
