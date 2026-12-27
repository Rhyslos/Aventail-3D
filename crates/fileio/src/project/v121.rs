//! Version 121 of the project file ([decision 0348](../../../../docs/decisions/0348-colour-change-layers.md)):
//! version 120's, with Colour change layers (`v64::LayerV64::change`): what
//! each does to the colours under it. Such a layer has no tiles, colour or
//! layers of its own.
//!
//! An older app would take one for an empty paint layer, and lose what it
//! does on saving, so the version goes up. A preset file holding one has a
//! format of its own for the same reason ([`crate::preset`]).

use super::v1::Problem;
use super::v96::{GradientV96, gradient_from, gradient_of};
use crate::limits::Bounded;
use paint::{ColourChange, ColourSwap};
use serde::{Deserialize, Serialize};
use words::tr;

/// A stored Colour change.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct ColourChangeV121 {
    /// In degrees.
    pub(crate) hue: f32,
    pub(crate) saturation: f32,
    pub(crate) lightness: f32,
    pub(crate) contrast: f32,
    pub(crate) warmth: f32,
    pub(crate) shadows: f32,
    pub(crate) highlights: f32,
    /// Each colour, and what it becomes.
    pub(crate) swaps: Bounded<([u8; 3], [u8; 3])>,
    pub(crate) near: f32,
    pub(crate) run_on: bool,
    pub(crate) run: GradientV96,
}

/// `change` as stored.
pub(crate) fn change_of(change: &ColourChange) -> ColourChangeV121 {
    ColourChangeV121 {
        hue: change.hue,
        saturation: change.saturation,
        lightness: change.lightness,
        contrast: change.contrast,
        warmth: change.warmth,
        shadows: change.shadows,
        highlights: change.highlights,
        swaps: change.swaps.iter().map(|s| (s.from, s.to)).collect(),
        near: change.near,
        run_on: change.run_on,
        run: gradient_of(&change.run),
    }
}

/// A stored Colour change, checked: too many colours, or numbers out of
/// range, are refused.
pub(crate) fn change_from(stored: ColourChangeV121) -> Result<ColourChange, Problem> {
    let damaged = || -> Problem { tr("its painted textures are damaged").into() };
    let change = ColourChange {
        hue: stored.hue,
        saturation: stored.saturation,
        lightness: stored.lightness,
        contrast: stored.contrast,
        warmth: stored.warmth,
        shadows: stored.shadows,
        highlights: stored.highlights,
        swaps: (stored.swaps.into_iter())
            .map(|(from, to)| ColourSwap { from, to })
            .collect(),
        near: stored.near,
        run_on: stored.run_on,
        run: gradient_from(stored.run).ok_or_else(damaged)?,
    };
    change.is_valid().then_some(change).ok_or_else(damaged)
}
