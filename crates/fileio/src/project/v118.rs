//! Version 118 of the project file ([decision 0337](../../../../docs/decisions/0337-strokes-follow-the-hand.md)):
//! version 117's, with a third way of working out where a stroke's paint
//! lands (`v65::StrokeV65::laying` 2: edges smoothed to the texel, grain
//! that belongs to the shape, weak paint that gets to its colour) and what
//! it goes by, kept with each stroke in [`FineV118`]. Strokes in files from
//! before stay as they were painted.

use crate::limits::Bounded;
use paint::StrokeRecord;
use serde::{Deserialize, Serialize};

/// What a stroke laid the third way goes by.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub(crate) struct FineV118 {
    /// How wide the grain was that its tip caught on, 0 for none.
    pub(crate) grain: f32,
    /// The stroke's own number.
    pub(crate) seed: u32,
    /// How the pen leant at each dab, along the stroke and across it: none
    /// for a stroke it never leant in, or whose tip takes no notice.
    #[serde(default = "Bounded::new")]
    pub(crate) leans: Bounded<[f32; 2]>,
}

impl FineV118 {
    /// What to store of `stroke`: nothing for one laid as before.
    pub(crate) fn of(stroke: &StrokeRecord) -> Option<Self> {
        let leans =
            stroke.brush().minds_the_lean() && stroke.dabs.iter().any(|d| d.lean != glam::Vec2::ZERO);
        stroke.laying.is_fine().then(|| Self {
            grain: stroke.grain,
            seed: stroke.seed,
            leans: if leans {
                stroke.dabs.iter().map(|d| d.lean.to_array()).collect()
            } else {
                Bounded::new()
            },
        })
    }
}
