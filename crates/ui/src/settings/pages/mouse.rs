//! Mouse and pen: how they move the view.

use super::{Page, PageOf, SectionOf};
use crate::text;
use config::Setting;
use tools::Scheme;

/// Which mouse buttons move the view (decision 0015).
pub(crate) const SCHEME: Setting<Scheme> = Setting::new(
    "mouse.scheme",
    text!("How you move the view"),
    Scheme::MouseOnly,
)
.tip(text!(
    "Which mouse buttons turn, slide and zoom the view. Also chosen from the button in the \
     viewport's bottom-right corner."
))
.words(text!(
    "navigation controls scheme orbit pan zoom camera buttons tumble dolly track"
));
/// Whether Alt and the mouse move the view in every scheme.
pub(crate) const ALT_EVERYWHERE: Setting<bool> = Setting::new(
    "mouse.alt_everywhere",
    text!("Alt + mouse works in every scheme"),
    true,
)
.tip(text!(
    "Alt with the left, middle and right button always turns, slides and zooms, whichever way \
     you chose above."
))
.words(text!("navigation orbit pan zoom tablet"));
/// Whether orbiting and zooming go round what is under the mouse
/// (decision 0017).
pub(crate) const AROUND_CURSOR: Setting<bool> = Setting::new(
    "mouse.around_cursor",
    text!("Orbit and zoom around the point under the mouse"),
    true,
)
.says(text!("Off: around the middle of the view"))
.words(text!("zoom to cursor pivot depth auto camera navigation"));
/// Whether orbiting goes the other way.
pub(crate) const INVERT_ORBIT: Setting<bool> =
    Setting::new("mouse.invert_orbit", text!("Invert orbit direction"), false)
        .says(text!("The view turns the other way as you drag"))
        .words(text!("reverse flip navigation camera"))
        .rare();
/// Whether the turning point is shown while orbiting (decision 0080).
pub(crate) const SHOW_PIVOT: Setting<bool> = Setting::new(
    "mouse.show_pivot",
    text!("Show the turning point while orbiting"),
    true,
)
.tip(crate::viewport::chrome::SHOW_PIVOT_HELP)
.words(text!("pivot marker navigation ring"));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Mouse,
    name: text!("Mouse and pen"),
    sections: &[SectionOf::new(
        text!("Moving the view"),
        &[
            at!(SCHEME, view.navigation.scheme),
            at!(AROUND_CURSOR, view.navigation.around_cursor),
            at!(SHOW_PIVOT, view.navigation.show_pivot),
            at!(ALT_EVERYWHERE, view.navigation.alt_everywhere),
            at!(INVERT_ORBIT, view.navigation.invert_orbit),
        ],
    )],
};
