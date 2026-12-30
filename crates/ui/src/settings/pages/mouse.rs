//! Mouse and pen: how they move the view.

use crate::settings::held::Held;
use crate::text;
use config::Setting;
use tools::Scheme;

/// Which mouse buttons move the view (decision 0015).
pub(crate) const SCHEME: Setting<Scheme> = Setting::new(
    "mouse.scheme",
    text!("Navigation controls"),
    Scheme::MouseOnly,
);
/// Whether Alt and the mouse move the view in every scheme.
pub(crate) const ALT_EVERYWHERE: Setting<bool> = Setting::new(
    "mouse.alt_everywhere",
    text!("Alt + mouse works in every scheme"),
    true,
);
/// Whether orbiting and zooming go round what is under the mouse
/// (decision 0017).
pub(crate) const AROUND_CURSOR: Setting<bool> = Setting::new(
    "mouse.around_cursor",
    text!("Orbit and zoom around the point under the mouse"),
    true,
);
/// Whether orbiting goes the other way.
pub(crate) const INVERT_ORBIT: Setting<bool> =
    Setting::new("mouse.invert_orbit", text!("Invert orbit direction"), false);
/// Whether the turning point is shown while orbiting (decision 0080).
pub(crate) const SHOW_PIVOT: Setting<bool> = Setting::new(
    "mouse.show_pivot",
    text!("Show the turning point while orbiting"),
    true,
);

pub(super) const HELD: &[&dyn Held] = &[
    at!(SCHEME, view.navigation.scheme),
    at!(ALT_EVERYWHERE, view.navigation.alt_everywhere),
    at!(AROUND_CURSOR, view.navigation.around_cursor),
    at!(INVERT_ORBIT, view.navigation.invert_orbit),
    at!(SHOW_PIVOT, view.navigation.show_pivot),
];
