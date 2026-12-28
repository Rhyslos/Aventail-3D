//! Version 127 of the project file: version 126's, with
//!
//! - what was painted on a smart mask, kept apart from the mask as made
//!   (`v67::MaskV67::touch`, [decision 0356](../../../../docs/decisions/0356-touching-up-smart-masks.md));
//! - textures that tile, and the strokes painted on them (`repeats` on
//!   `v64::SetV64`, `v120::PaintingV120` and `v65::StrokeV65`,
//!   [decision 0357](../../../../docs/decisions/0357-tiling-materials.md));
//! - the project's reference picture ([`ReferenceV127`],
//!   [decision 0355](../../../../docs/decisions/0355-a-reference-picture.md)).
//!
//! An older app would drop all three, and save the project without them, so
//! the version goes up.

use super::v1::Problem;
use super::v125::{PictureV125, picture_from, picture_of};
use paint::Reference;
use serde::{Deserialize, Serialize};
use words::tr;

/// The project's reference picture, as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ReferenceV127 {
    /// Its file's name.
    pub(crate) name: String,
    pub(crate) picture: PictureV125,
}

/// `reference` as stored.
pub(crate) fn reference_of(reference: &Reference) -> ReferenceV127 {
    ReferenceV127 {
        name: reference.name.clone(),
        picture: picture_of(&reference.picture),
    }
}

/// The stored reference picture, checked.
pub(crate) fn reference_from(stored: ReferenceV127) -> Result<Reference, Problem> {
    let damaged = || -> Problem { tr("its reference picture is damaged").into() };
    let reference = Reference {
        name: stored.name,
        picture: picture_from(&stored.picture, damaged)?,
    };
    reference
        .is_valid()
        .then_some(reference)
        .ok_or_else(damaged)
}
