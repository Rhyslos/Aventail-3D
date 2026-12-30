//! The settings, each described once, in a file for each page of the
//! Settings window ([the plan](../../../../docs/plans/settings-overhaul.md),
//! part 2).
//!
//! **To add a setting:**
//!
//! 1. Describe it in its page's file: a `Setting` with an id that is never
//!    used again, its name and its standard value; a line under its name
//!    (`says`) when the name doesn't say it all, or a `tip`; other words to
//!    find it by; for a number its range, unit and slider.
//! 2. Add it to a section of that page, as `own!(…)`. A section shows six
//!    rows or so, never more than eight: the seldom changed are `rare()`
//!    and wait under More.
//! 3. Read it where it does its work, with `Workbench::setting`, and change
//!    it with `Workbench::change_setting`.
//!
//! Its row in the window, search, the command search, keeping it in the
//! file, joining it with another window's, saying when it can't be read,
//! handing it to every tab, going back to standard and its line in the
//! manual then come by themselves.
//!
//! A section has two more kinds, for values that parts of the app read from
//! a struct of their own ([`InUse`](super::InUse)): `at!`, and `flipped!`
//! for one whose struct says the opposite. A page's `REMEMBERED` holds what
//! is no row: `remembered!` for what is changed and remembered elsewhere in
//! the app, such as the last export's choices, and `quiet!` for what the
//! app keeps for itself.

use super::held::Held;
use super::rows::Row;
use crate::text;
use serde::{Deserialize, Serialize};

pub(crate) mod colours;
pub(crate) mod exporting;
pub(crate) mod general;
pub(crate) mod interface;
pub(crate) mod keys;
pub(crate) mod mouse;
pub(crate) mod painting;
pub(crate) mod saving;
pub(crate) mod scripts;
pub(crate) mod selecting;
pub(crate) mod speed;
pub(crate) mod uvs;
pub(crate) mod viewport;

/// A page of the Settings window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Page {
    /// What is changed most, projects, questions and updates.
    #[default]
    General,
    /// Its size, bars and menus.
    Interface,
    /// Which keys add to a selection.
    Keys,
    /// Moving the view.
    Mouse,
    /// Its look and what it draws.
    Viewport,
    /// The accent and the selection.
    Colours,
    /// Selecting, snapping and moving things.
    Selecting,
    /// The UV tools.
    Uvs,
    /// The Paint page.
    Painting,
    /// What holds for every export.
    Exporting,
    /// Their limits.
    Scripts,
    /// Backup copies, and the settings themselves.
    Saving,
    /// How it draws, and what it keeps in memory.
    Speed,
    /// What belongs to the project and is saved in it.
    Project,
}

/// One page, described.
pub(crate) struct PageOf {
    pub(crate) page: Page,
    /// Its name, in English.
    pub(crate) name: &'static str,
    pub(crate) sections: &'static [SectionOf],
}

/// Settings that belong together, under a heading.
pub(crate) struct SectionOf {
    /// The heading, in English.
    pub(crate) name: &'static str,
    pub(crate) rows: &'static [&'static dyn Row],
    /// Whether its rows are other pages', shown here too: they are found
    /// and counted there.
    pub(crate) repeats: bool,
    /// Whether it is there only while its settings do something.
    pub(crate) hides_when_off: bool,
    /// What stands under its rows besides settings.
    pub(crate) extra: Option<Extra>,
}

impl SectionOf {
    /// `rows` under the heading `name`.
    pub(super) const fn new(name: &'static str, rows: &'static [&'static dyn Row]) -> Self {
        Self {
            name,
            rows,
            repeats: false,
            hides_when_off: false,
            extra: None,
        }
    }
}

/// What a section shows under its rows that is no setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Extra {
    /// What the last look for a new version found, and the one skipped.
    Updates,
    /// A button to the Keys window.
    KeysWindow,
    /// A button to the Script manager.
    ScriptManager,
    /// Where backup copies are.
    BackupFolder,
    /// Where the settings are, and putting them all back.
    SettingsFile,
    /// How much of its memory undo uses.
    UndoInUse,
    /// Where an export's other choices are.
    LastExport,
    /// Buttons that make one's own look like one of the others.
    StartLook,
}

/// The pages in their groups, in the order of the side list. This project's
/// page isn't among them: what is on it belongs to the project
/// ([`super::this_project`]).
pub(crate) const GROUPS: &[(&str, &[&PageOf])] = &[
    (
        text!("App"),
        &[&general::PAGE, &interface::PAGE, &keys::PAGE, &mouse::PAGE],
    ),
    (
        text!("View"),
        &[&viewport::PAGE, &colours::PAGE, &selecting::PAGE],
    ),
    (
        text!("Work"),
        &[
            &uvs::PAGE,
            &painting::PAGE,
            &exporting::PAGE,
            &scripts::PAGE,
        ],
    ),
    (text!("Computer"), &[&saving::PAGE, &speed::PAGE]),
];

/// The name of This project's page.
pub(crate) const PROJECT: &str = text!("This project");

/// What is kept and is no row, page by page.
pub(super) const REMEMBERED: &[&[&dyn Held]] = &[
    general::REMEMBERED,
    interface::REMEMBERED,
    selecting::REMEMBERED,
    viewport::REMEMBERED,
    uvs::REMEMBERED,
    exporting::REMEMBERED,
    scripts::REMEMBERED,
];

/// Every page but This project's, in order.
pub(crate) fn all() -> impl Iterator<Item = &'static PageOf> {
    GROUPS.iter().flat_map(|(_, pages)| pages.iter().copied())
}

/// Every setting that has a row, once, with its page and section.
pub(crate) fn rows() -> impl Iterator<Item = (&'static PageOf, &'static SectionOf, &'static dyn Row)>
{
    all().flat_map(|page| {
        let own = page.sections.iter().filter(|s| !s.repeats);
        own.flat_map(move |section| section.rows.iter().map(move |row| (page, section, *row)))
    })
}

/// The page called `page`; `None` for This project's.
pub(crate) fn of(page: Page) -> Option<&'static PageOf> {
    all().find(|p| p.page == page)
}

/// The name of `page`, in English.
pub(crate) fn name(page: Page) -> &'static str {
    of(page).map_or(PROJECT, |p| p.name)
}
