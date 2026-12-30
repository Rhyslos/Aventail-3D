//! Colours and sizes: the accent, and how the selection stands out.

use crate::settings::held::Held;
use crate::text;
use config::Setting;
use crate::theme::Accent;

/// The one colour that marks what is active.
pub(crate) const ACCENT: Setting<Accent> =
    Setting::new("colours.accent", text!("Accent colour"), Accent::Red);
/// Whether the selection is larger, with a dark rim (decision 0126).
pub(crate) const HIGH_CONTRAST: Setting<bool> =
    Setting::new("colours.high_contrast", text!("High contrast"), false);

pub(super) const HELD: &[&dyn Held] = &[
    at!(ACCENT, accent),
    at!(HIGH_CONTRAST, view.high_contrast),
];
