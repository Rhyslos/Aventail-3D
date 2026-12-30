//! Keys: which add to a selection, and the keyboard drawn in the Keys
//! window. The keys themselves can't be changed yet (round 7 of the
//! [plan](../../../../../docs/plans/settings-overhaul.md)).

use super::{Extra, Page, PageOf, SectionOf};
use crate::KeyboardLayout;
use crate::selecting::SelectKeys;
use crate::text;
use config::Setting;

/// Which keys add to and take from the selection (decision 0029).
pub(crate) const SELECTION: Setting<SelectKeys> = Setting::new(
    "selecting.keys",
    text!("Selection keys"),
    SelectKeys::CtrlAddsShiftRemoves,
)
.says(text!(
    "For clicks, boxes, lassos, the brush and double-clicks alike"
))
.tip(text!(
    "Which key adds to the selection and which takes away. A plain click or drag always starts \
     a new selection; Alt + double-click selects a ring."
))
.words(text!("ctrl shift add remove deselect toggle modifier"));
/// Which keyboard the Keys window draws.
pub(crate) const DRAWN: Setting<Option<KeyboardLayout>> = Setting::new(
    "keys.drawn_keyboard",
    text!("Keyboard in the Keys window"),
    None,
)
.words(text!("layout qwerty qwertz azerty language"));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Keys,
    name: text!("Keys"),
    sections: &[
        SectionOf::new(
            text!("Adding to a selection"),
            &[at!(SELECTION, view.select_keys)],
        ),
        SectionOf {
            extra: Some(Extra::KeysWindow),
            ..SectionOf::new(text!("All the keys"), &[at!(DRAWN, view.keyboard)])
        },
    ],
};
