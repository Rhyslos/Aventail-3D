//! Version 117 of the project file ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)):
//! version 116's, with two more things kept of each brush stroke, so it
//! can be painted again (at another texture size) as it was painted:
//!
//! - which way of working out where paint lands it was painted with
//!   (`v65::StrokeV65::laying`): files before version 117 have every
//!   stroke measured straight through space, as they were painted;
//! - which way the stroke went at each dab, for the tips that follow it
//!   (`v65::StrokeV65::ways`, [`WayV117`]).

use paint::{DabRecord, Laying, StrokeRecord};
use serde::{Deserialize, Serialize};

/// Which way a stroke went at a dab, along the surface, and whether the
/// dab is mirror painting's other side.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct WayV117(pub(crate) [f32; 3], pub(crate) bool);

impl WayV117 {
    fn of(dab: &DabRecord) -> Self {
        Self(dab.way.to_array(), dab.mirrored)
    }
}

/// The ways of `stroke`'s dabs to store: none when its dabs look the
/// same whichever way it goes.
pub(crate) fn ways_of(stroke: &StrokeRecord) -> crate::limits::Bounded<WayV117> {
    if stroke.brush().needs_a_way() {
        stroke.dabs.iter().map(WayV117::of).collect()
    } else {
        crate::limits::Bounded::new()
    }
}

/// The number a way of working a stroke out is stored as (2 since version
/// 118).
pub(crate) fn laying_index(laying: Laying) -> u8 {
    match laying {
        Laying::Straight => 0,
        Laying::Along => 1,
        Laying::Fine => 2,
    }
}

/// The way of working a stroke out stored as `index`, if known.
pub(crate) fn laying_from(index: u8) -> Option<Laying> {
    match index {
        0 => Some(Laying::Straight),
        1 => Some(Laying::Along),
        2 => Some(Laying::Fine),
        _ => None,
    }
}
