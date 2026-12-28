//! Version 67 of the project file ([decision 0182](../../../../docs/decisions/0182-masks-and-polygon-fill.md)):
//! version 66's, with layer masks (`v64::LayerV64::mask`, stored as
//! [`MaskV67`]: the painted tiles, white or black, inverted, and the
//! strokes painted on it) and what the polygon fill tool filled in each
//! stroke (`v65::StrokeV65::fills`). Files before version 67 hold neither.

use super::v1::Problem;
use super::v64::{TileV64, image_from, tiles_of};
use super::v122::Tips;
use crate::limits::Bounded;
use paint::Mask;
use serde::{Deserialize, Serialize};

/// A layer's mask as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MaskV67 {
    /// Its painted tiles.
    pub(crate) tiles: Bounded<TileV64>,
    /// Whether the unpainted mask shows the layer.
    pub(crate) white: bool,
    /// Whether it works the other way round.
    pub(crate) inverted: bool,
    /// The strokes painted on it.
    pub(crate) strokes: Bounded<super::v65::StrokeV65>,
    /// A smart mask's settings (version 73).
    #[serde(default)]
    pub(crate) smart: Option<super::v73::SmartMaskV73>,
    /// What was painted on a smart mask (version 127); `tiles` are then
    /// the mask as made from its settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) touch: Option<Bounded<TileV64>>,
}

/// The mask to store.
pub(crate) fn mask_of(mask: &Mask) -> MaskV67 {
    let made = mask.touch.as_ref().map_or(&mask.image, |t| &t.made);
    MaskV67 {
        tiles: tiles_of(made),
        white: mask.white,
        inverted: mask.inverted,
        strokes: super::v65::strokes_of(&mask.strokes),
        smart: mask.smart.as_ref().map(super::v73::smart_of),
        touch: mask.touch.as_ref().map(|t| tiles_of(&t.painted)),
    }
}

/// The stored mask of a texture set `size` pixels across, checked.
pub(crate) fn mask_from(stored: MaskV67, size: u32, tips: &Tips) -> Result<Mask, Problem> {
    let made = image_from(stored.tiles, size)?;
    let smart = stored.smart.map(super::v73::smart_from).transpose()?;
    let painted = stored.touch.map(|t| image_from(t, size)).transpose()?;
    // (A mask that isn't a smart one has nothing to touch up: what a file
    // says of it is left out.)
    let touch = painted
        .filter(|_| smart.is_some())
        .map(|painted| paint::Touch {
            made: made.clone(),
            painted,
        });
    Ok(Mask {
        image: touch.as_ref().map_or(made, paint::Touch::shown),
        white: stored.white,
        inverted: stored.inverted,
        strokes: super::v65::strokes_from(stored.strokes, tips)?,
        smart,
        touch,
    })
}
