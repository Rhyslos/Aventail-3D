//! General: projects, units, questions and updates.

use super::{Extra, Page, PageOf, SectionOf};
use crate::settings::held::Held;
use crate::text;
use crate::units::Units;
use crate::viewport::TabSleep;
use config::Setting;

/// Whether New and Open start a new tab (decision 0266).
pub(crate) const OPEN_IN_NEW_TAB: Setting<bool> = Setting::new(
    "general.open_in_new_tab",
    text!("New and Open start a new tab"),
    true,
)
.says(text!(
    "Off, they take the place of the project in the tab in use"
))
.tip(text!(
    "On, File → New and Open start a new tab (or use the tab in use while its project is empty \
     and untouched). Off, they replace the project in the tab in use, asking to save it first."
))
.words(text!("file window document"));
/// When a tab left for another goes to sleep (decision 0267).
pub(crate) const TABS_SLEEP: Setting<TabSleep> = Setting::new(
    "general.tabs_sleep",
    text!("Tabs sleep"),
    TabSleep::After2Minutes,
)
.says(text!(
    "A sleeping tab gives back memory and wakes as you left it"
))
.tip(text!(
    "A tab you leave goes to sleep: what is costly to keep ready (its shapes and textures on the \
     graphics card, worked-out pictures) is let go of, and everything else is kept, unsaved \
     changes included. When the computer runs low on memory, tabs sleep at once (unless this is \
     Never)."
))
.words(text!("memory ram unload suspend graphics card vram"));
/// The units new projects start with.
pub(crate) const NEW_UNITS: Setting<Units> = Setting::new(
    "general.units_of_new_projects",
    text!("Units of new projects"),
    Units::Metres,
)
.says(text!("This project's own are on the page This project"))
.words(text!("metres centimetres scale length measure meters"));
/// Whether Dissolve asks first across a sharp corner (decision 0057).
pub(crate) const ASK_BEFORE_DISSOLVING: Setting<bool> = Setting::new(
    "general.ask_before_dissolving",
    text!("Ask before dissolving across a sharp corner"),
    true,
)
.tip(text!(
    "Dissolving where polygons meet at more than 30° makes one bent polygon, which shades \
     badly. Delete is usually what's wanted there."
))
.words(text!("warning confirm question dialog remove"));
/// Whether the app looks for new versions (decision 0169).
pub(crate) const LOOK_FOR_UPDATES: Setting<bool> = Setting::new(
    "general.look_for_updates",
    text!("Look for new versions"),
    true,
)
.says(text!("Nothing is sent but the question to GitHub"))
.tip(text!(
    "An installed copy looks for a new version when it starts and every few hours, downloads it \
     while you work, and asks before it restarts. Off, the app never looks: download new \
     versions from the project's Releases page instead."
))
.words(text!("update upgrade internet online privacy telemetry"));
/// The build the person chose to skip (decision 0173).
pub(crate) const SKIPPED_UPDATE: Setting<Option<u32>> = Setting::new(
    "general.skipped_update",
    text!("The new version skipped"),
    None,
);

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::General,
    name: text!("General"),
    sections: &[
        SectionOf {
            repeats: true,
            ..SectionOf::new(
                text!("Often changed"),
                &[
                    own!(super::interface::SIZE),
                    at!(super::mouse::SCHEME, view.navigation.scheme),
                    at!(super::viewport::LOOK, view.look),
                    at!(super::colours::ACCENT, accent),
                    at!(super::selecting::SNAPPING, view.snap.on),
                    at!(super::saving::BACKUPS, autosave.on),
                ],
            )
        },
        SectionOf::new(
            text!("Projects"),
            &[
                at!(OPEN_IN_NEW_TAB, view.open_in_new_tab),
                at!(NEW_UNITS, new_units),
            ],
        ),
        SectionOf::new(
            text!("Questions"),
            &[flipped!(
                ASK_BEFORE_DISSOLVING,
                view.dissolve_without_warning
            )],
        ),
        SectionOf {
            extra: Some(Extra::Updates),
            ..SectionOf::new(
                text!("Updates"),
                &[at!(LOOK_FOR_UPDATES, view.check_for_updates)],
            )
        },
    ],
};

/// What has a button of its own under Updates.
pub(super) const REMEMBERED: &[&dyn Held] = &[at!(SKIPPED_UPDATE, view.skipped_update)];
