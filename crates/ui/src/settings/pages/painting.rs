//! Painting: what the Paint page starts with.

use super::{Page, PageOf, SectionOf};
use crate::text;
use config::{Setting, Unit};

/// Whether the ground's grid is shown on the Paint page.
pub(crate) const GRID: Setting<bool> = Setting::new(
    "view.paint_grid",
    text!("Show the grid on the Paint page"),
    false,
)
.says(text!("Off, only the model shows"))
.words(text!("ground floor lines"));
/// How strongly a stencil, or the projection brush's picture, shows over
/// the views (decision 0353).
pub(crate) const PICTURE_SHOWN: Setting<f32> = Setting::new(
    "painting.picture_shown",
    text!("How strongly a picture over the view shows"),
    0.5,
)
.within(0.05, 1.0)
.says(text!("A stencil's, or the projection brush's"))
.tip(text!(
    "The same as Shown in the Paint tab, and kept for the next time. It changes only what you \
     see, not what you paint."
))
.words(text!(
    "stencil projection opacity transparency overlay reference mask"
))
.unit(Unit::Share)
.slider(0.05, 1.0, 0.05);
/// How much of the view a new decal fills (decision 0353).
pub(crate) const DECAL_SIZE: Setting<f32> =
    Setting::new("painting.decal_size", text!("Size of a new decal"), 0.3)
        .within(0.05, 1.0)
        .says(text!("How much of the view it fills when you lay it"))
        .tip(text!(
            "Never more than about half of the shape it lies on, however big this is. Its box \
             on the model sizes it afterwards."
        ))
        .words(text!("sticker picture logo stamp scale"))
        .unit(Unit::Share)
        .slider(0.05, 1.0, 0.05);

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Painting,
    name: text!("Painting"),
    sections: &[
        SectionOf::new(
            text!("The view while painting"),
            &[at!(GRID, view.paint_grid)],
        ),
        SectionOf::new(
            text!("Stencils and decals"),
            &[at!(PICTURE_SHOWN, picture_shown), own!(DECAL_SIZE)],
        ),
    ],
};
