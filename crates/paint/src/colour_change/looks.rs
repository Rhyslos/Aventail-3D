//! Ready looks for a Colour change layer: a start to go on from.

use super::ColourChange;

/// A ready look: where the sliders stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourLook {
    /// Everything towards orange, as in evening sun.
    Warmer,
    /// Everything towards blue.
    Cooler,
    /// Stronger colours, a little more contrast.
    Stronger,
    /// Weaker colours and dark parts gone pale, as old cloth and paint do.
    Faded,
    /// Deeper dark parts, the rest as it was.
    DarkerShadows,
    /// Cool, dark and weak, as by moonlight.
    Night,
}

impl ColourLook {
    /// Every look, as a list shows them.
    pub const ALL: [Self; 6] = [
        Self::Warmer,
        Self::Cooler,
        Self::Stronger,
        Self::Faded,
        Self::DarkerShadows,
        Self::Night,
    ];

    /// `of` with its sliders where this look has them. Its swapped colours
    /// and its run of colours stay.
    pub fn on(self, of: &ColourChange) -> ColourChange {
        let mut out = ColourChange {
            swaps: of.swaps.clone(),
            near: of.near,
            run_on: of.run_on,
            run: of.run,
            ..ColourChange::default()
        };
        match self {
            Self::Warmer => {
                out.warmth = 0.35;
                out.saturation = 0.05;
            }
            Self::Cooler => {
                out.warmth = -0.35;
            }
            Self::Stronger => {
                out.saturation = 0.35;
                out.contrast = 0.15;
            }
            Self::Faded => {
                out.saturation = -0.35;
                out.contrast = -0.2;
                out.shadows = 0.3;
                out.warmth = 0.08;
            }
            Self::DarkerShadows => {
                out.shadows = -0.5;
                out.saturation = 0.05;
            }
            Self::Night => {
                out.warmth = -0.6;
                out.saturation = -0.3;
                out.lightness = -0.4;
            }
        }
        out
    }
}
