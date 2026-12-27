//! Colour change layers ([decision 0348](../../../docs/decisions/0348-colour-change-layers.md)):
//! a layer without paint of its own that changes the colours of what lies
//! under it, and never the paint itself: "all the wood a little warmer, on
//! the last day".
//!
//! It works on the mix of the layers under it in its list (the set's own,
//! or its group's), or, clipped, on the layer it is clipped to. How much is
//! there stays as it is, and so do the realism channels. Its settings say
//! which colour becomes which ([`ColourChange::changed`]); a texel's colour
//! says all there is to know about it, so they are worked out once for a
//! grid of colours (`Table`), and mixing reads that, however many
//! settings are in use.

mod looks;
mod seen;
mod sums;
mod table;

pub use looks::ColourLook;
pub use seen::Seen;
pub(crate) use table::Table;

use matgraph::ColourGradient;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The most colours one layer turns into others.
pub const MAX_SWAPS: usize = 4;

/// One colour that becomes another, and everything near it with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourSwap {
    /// The colour as painted (sRGB).
    pub from: [u8; 3],
    /// What it becomes.
    pub to: [u8; 3],
}

/// What a Colour change layer does, in the order it is done: the swapped
/// colours, the run of colours, then the sliders. With everything in the
/// middle nothing changes ([`Self::is_neutral`]).
#[derive(Debug, Clone, PartialEq)]
pub struct ColourChange {
    /// Turns the colours round the colour wheel, in degrees, -180 to 180.
    pub hue: f32,
    /// How strong the colours are: -1 greys, 1 the strongest.
    pub saturation: f32,
    /// How light, -1 to 1. Black and white stay.
    pub lightness: f32,
    /// How far apart light and dark are, -1 to 1.
    pub contrast: f32,
    /// Towards orange (1) or blue (-1), as light as before.
    pub warmth: f32,
    /// How light the dark parts are, -1 to 1.
    pub shadows: f32,
    /// How light the light parts are, -1 to 1.
    pub highlights: f32,
    /// Colours that become others, at most [`MAX_SWAPS`].
    pub swaps: Vec<ColourSwap>,
    /// How near a colour has to be to a swapped one to go with it, 0 to 1.
    pub near: f32,
    /// Whether dark to light becomes [`Self::run`].
    pub run_on: bool,
    /// The run of colours, dark to light.
    pub run: ColourGradient,
}

impl Default for ColourChange {
    fn default() -> Self {
        Self {
            hue: 0.0,
            saturation: 0.0,
            lightness: 0.0,
            contrast: 0.0,
            warmth: 0.0,
            shadows: 0.0,
            highlights: 0.0,
            swaps: Vec::new(),
            near: Self::NEAR,
            run_on: false,
            run: Self::standard_run(),
        }
    }
}

/// A slider's hold on its setting.
type Slider<'a> = &'a mut f32;

impl ColourChange {
    /// How near counts as near to begin with.
    pub const NEAR: f32 = 0.4;

    /// The run of colours to begin with: cool darks to warm lights.
    pub fn standard_run() -> ColourGradient {
        let c = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        ColourGradient::two(c([38, 30, 62]), c([255, 238, 206]))
            .with_stop_added()
            .map_or_else(
                || ColourGradient::two([0.0; 3], [1.0; 3]),
                |run| {
                    run.with_stop(
                        2,
                        matgraph::GradientStop {
                            at: 0.55,
                            colour: c([164, 92, 74]),
                        },
                    )
                },
            )
    }

    /// The sliders that go from -1 to 1.
    fn sliders(&self) -> [f32; 6] {
        [
            self.saturation,
            self.lightness,
            self.contrast,
            self.warmth,
            self.shadows,
            self.highlights,
        ]
    }

    /// The same, to change.
    pub fn sliders_mut(&mut self) -> [Slider<'_>; 6] {
        [
            &mut self.saturation,
            &mut self.lightness,
            &mut self.contrast,
            &mut self.warmth,
            &mut self.shadows,
            &mut self.highlights,
        ]
    }

    /// Whether it changes nothing: every slider in the middle, no colour
    /// swapped for another, no run of colours.
    pub fn is_neutral(&self) -> bool {
        self.hue == 0.0
            && self.sliders().iter().all(|s| *s == 0.0)
            && !self.run_on
            && self.swaps.iter().all(|s| s.from == s.to)
    }

    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        // (No range holds a number that isn't real.)
        (-180.0..=180.0).contains(&self.hue)
            && self.sliders().iter().all(|s| (-1.0..=1.0).contains(s))
            && (0.0..=1.0).contains(&self.near)
            && self.swaps.len() <= MAX_SWAPS
            && self.run.is_allowed()
    }

    /// What the colour `c` (sRGB, 0 to 1) becomes.
    pub fn changed(&self, c: [f32; 3]) -> [f32; 3] {
        if self.is_neutral() {
            return c;
        }
        sums::Sums::of(self).changed(sums::Point::of(c))
    }
}

/// A Colour change layer's settings, shared, with the table worked out from
/// them. They are changed by making another.
#[derive(Clone)]
pub struct SharedChange(Arc<Shared>);

struct Shared {
    settings: ColourChange,
    /// The table, while a mix (or anyone) holds on to it: half a megabyte
    /// that undo steps needn't keep.
    table: Mutex<Weak<Table>>,
}

impl SharedChange {
    /// `settings` to be used by a layer.
    pub fn new(settings: ColourChange) -> Self {
        Self(Arc::new(Shared {
            settings,
            table: Mutex::new(Weak::new()),
        }))
    }

    /// Its settings.
    pub fn settings(&self) -> &ColourChange {
        &self.0.settings
    }

    /// Its table of colours, worked out if nobody has it now. Kept as long
    /// as what is returned is.
    pub(crate) fn table(&self) -> Arc<Table> {
        let mut kept = self.0.table.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(table) = kept.upgrade() {
            return table;
        }
        let table = Arc::new(Table::of(&self.0.settings));
        *kept = Arc::downgrade(&table);
        table
    }
}

impl std::fmt::Debug for SharedChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.settings.fmt(f)
    }
}

impl PartialEq for SharedChange {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.settings == other.0.settings
    }
}

#[cfg(test)]
mod tests;
