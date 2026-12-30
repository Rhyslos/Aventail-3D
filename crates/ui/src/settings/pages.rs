//! The settings, each described once, in a file for each page of the
//! Settings window to come
//! ([the plan](../../../../docs/plans/settings-overhaul.md), part 2).
//!
//! **To add a setting:**
//!
//! 1. Describe it in its page's file: a `Setting` with an id that is never
//!    used again, its name and its standard value.
//! 2. Add it to that page's `HELD` list as `own!(…)`.
//! 3. Read it where it does its work, with `Workbench::setting`, and change
//!    it with `Workbench::change_setting`.
//!
//! Keeping it in the file, joining it with another window's, saying when
//! it can't be read, handing it to every tab and Restore standard then
//! come by themselves.
//!
//! A list has three more kinds, all for values that parts of the app read
//! from a struct of their own ([`InUse`](super::InUse)) and that were there
//! before this: `at!` for a setting in the window, `flipped!` for one whose
//! struct says the opposite, and `remembered!` for what is changed and
//! remembered elsewhere in the app, such as the last export's choices.

use super::held::Held;

pub(crate) mod colours;
pub(crate) mod exporting;
pub(crate) mod general;
pub(crate) mod interface;
pub(crate) mod mouse;
pub(crate) mod saving;
pub(crate) mod scripts;
pub(crate) mod selecting;
pub(crate) mod speed;
pub(crate) mod uvs;
pub(crate) mod viewport;

/// Every page's settings, in the order of the pages.
pub(super) const ALL: &[&[&dyn Held]] = &[
    general::HELD,
    interface::HELD,
    mouse::HELD,
    viewport::HELD,
    colours::HELD,
    selecting::HELD,
    uvs::HELD,
    exporting::HELD,
    scripts::HELD,
    saving::HELD,
    speed::HELD,
];
