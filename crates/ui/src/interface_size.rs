//! Interface size ([decision 0362](../../../docs/decisions/0362-settings-faults-first.md)):
//! how large everything the app draws is, but for the shapes in the 3D
//! view, on top of the scale the system gives its windows.
//!
//! egui could always scale the interface with `Ctrl + Plus`, `Minus` and
//! `0`, and kept the scale in its own memory; nothing in the app said so.
//! Now it is a setting like any other (`settings::pages::interface::SIZE`),
//! those are its keys, and egui's own are off.

use crate::settings::pages::interface::SIZE;
use config::Settings;
use egui::{Context, Key, KeyboardShortcut, Modifiers};
use std::ops::RangeInclusive;

/// The size as the app comes, in per cent.
pub const STANDARD: u32 = 100;
/// What it can be: typed, or taken over from an older version.
pub const RANGE: RangeInclusive<u32> = 50..=300;
/// What the buttons and keys go to; beyond that it is typed.
const COMFORTABLE: RangeInclusive<u32> = 75..=200;
/// How much one press of a key or button changes it.
const STEP: u32 = 10;

/// Larger.
pub(crate) const LARGER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Plus);
/// Larger, on the keyboards that print a plus only with Shift.
pub(crate) const LARGER_WITHOUT_SHIFT: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND, Key::Equals);
/// Smaller.
pub(crate) const SMALLER: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Minus);
/// Back to 100%.
pub(crate) const BACK: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Num0);

/// The setting's name.
pub(crate) const NAME: &str = crate::text!("Interface size");
/// Its actions' names, in the Keys window and the command search.
pub(crate) const LARGER_NAME: &str = crate::text!("Larger interface");
pub(crate) const SMALLER_NAME: &str = crate::text!("Smaller interface");
pub(crate) const BACK_NAME: &str = crate::text!("Interface back to 100%");

/// A way to change the size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Larger,
    Smaller,
    Back,
}

impl Change {
    /// What it makes of `size`: the next step of ten, or 100%. A size
    /// typed beyond what the steps reach is stepped back from, never
    /// jumped away from.
    pub(crate) fn of(self, size: u32) -> u32 {
        let size = within(size);
        match self {
            Self::Back => STANDARD,
            Self::Larger => ((size / STEP + 1) * STEP).min(size.max(*COMFORTABLE.end())),
            Self::Smaller => {
                (size.div_ceil(STEP).saturating_sub(1) * STEP).max(size.min(*COMFORTABLE.start()))
            }
        }
    }
}

/// `scale` (1 is as the system has it) as a size, within what it can be.
pub(crate) fn from_scale(scale: f32) -> u32 {
    if !scale.is_finite() {
        return STANDARD;
    }
    // Within the range first, so the number fits.
    let percent = (f64::from(scale) * 100.0).clamp(0.0, 1000.0).round() as u32;
    within(percent)
}

/// `size`, or the nearest one there is.
pub fn within(size: u32) -> u32 {
    size.clamp(*RANGE.start(), *RANGE.end())
}

/// The size in `settings`.
pub fn of(settings: &Settings) -> u32 {
    settings.get(&SIZE)
}

/// `settings` with the size at `scale`, which an older version left with
/// the drawing library (1 is as the system has it).
pub fn taken_over(mut settings: Settings, scale: f32) -> Settings {
    settings.set(&SIZE, from_scale(scale));
    settings
}

/// Draws everything at `size` from the next frame on, and keeps egui from
/// scaling on its own.
pub fn apply(ctx: &Context, size: u32) {
    if ctx.options(|o| o.zoom_with_keyboard) {
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
    }
    let scale = within(size) as f32 / 100.0;
    if ctx.zoom_factor() != scale {
        ctx.set_zoom_factor(scale);
    }
}

/// The change asked for with the keys this frame, if any. Not while a
/// mouse button is down: everything would jump under a drag.
pub(crate) fn asked_with_keys(ctx: &Context) -> Option<Change> {
    if ctx.input(|i| i.pointer.any_down()) {
        return None;
    }
    ctx.input_mut(|i| {
        let mut pressed = |keys: &KeyboardShortcut| i.consume_shortcut(keys);
        if pressed(&BACK) {
            Some(Change::Back)
        } else if pressed(&LARGER) || pressed(&LARGER_WITHOUT_SHIFT) {
            Some(Change::Larger)
        } else if pressed(&SMALLER) {
            Some(Change::Smaller)
        } else {
            None
        }
    })
}
