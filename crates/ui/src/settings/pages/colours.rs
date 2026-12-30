//! Colours and sizes: the accent, and how the selection stands out.

use super::{Page, PageOf, SectionOf};
use crate::text;
use crate::theme::Accent;
use config::Setting;

/// The one colour that marks what is active.
pub(crate) const ACCENT: Setting<Accent> =
    Setting::new("colours.accent", text!("Accent colour"), Accent::Red)
        .says(text!(
            "Marks what is active: the mode, the chosen option, the selection"
        ))
        .tip(text!(
            "The Paint and Sculpt pages always use the quiet Slate, which doesn't fight the \
             colours you paint."
        ))
        .words(text!("theme highlight red blue green color"));
/// Whether the selection is larger, with a dark rim (decision 0126).
pub(crate) const HIGH_CONTRAST: Setting<bool> =
    Setting::new("colours.high_contrast", text!("High contrast"), false)
        .says(text!("What is selected is drawn larger, with a dark rim"))
        .tip(text!(
            "Selected and hovered points, edges and polygons drawn larger with a dark rim, in \
             the viewport and the UV Editor, so they stand out on any colour."
        ))
        .words(text!(
            "easier to see accessibility outline selection vision"
        ));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Colours,
    name: text!("Colours and sizes"),
    sections: &[
        SectionOf::new(text!("Interface"), &[at!(ACCENT, accent)]),
        SectionOf::new(
            text!("Selection"),
            &[at!(HIGH_CONTRAST, view.high_contrast)],
        ),
    ],
};
