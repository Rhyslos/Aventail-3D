//! General: projects, units, questions and updates.

use crate::settings::held::Held;
use crate::text;
use config::Setting;
use crate::units::Units;
use crate::viewport::TabSleep;

/// Whether New and Open start a new tab (decision 0266).
pub(crate) const OPEN_IN_NEW_TAB: Setting<bool> = Setting::new(
    "general.open_in_new_tab",
    text!("New and Open start a new tab"),
    true,
);
/// When a tab left for another goes to sleep (decision 0267).
pub(crate) const TABS_SLEEP: Setting<TabSleep> = Setting::new(
    "general.tabs_sleep",
    text!("Tabs sleep"),
    TabSleep::After2Minutes,
);
/// The units new projects start with.
pub(crate) const NEW_UNITS: Setting<Units> = Setting::new(
    "general.units_of_new_projects",
    text!("Units of new projects"),
    Units::Metres,
);
/// Whether Dissolve asks first across a sharp corner (decision 0057).
pub(crate) const ASK_BEFORE_DISSOLVING: Setting<bool> = Setting::new(
    "general.ask_before_dissolving",
    text!("Ask before dissolving across a sharp corner"),
    true,
);
/// Whether the app looks for new versions (decision 0169).
pub(crate) const LOOK_FOR_UPDATES: Setting<bool> = Setting::new(
    "general.look_for_updates",
    text!("Look for new versions"),
    true,
);
/// The build the person chose to skip (decision 0173).
pub(crate) const SKIPPED_UPDATE: Setting<Option<u32>> = Setting::new(
    "general.skipped_update",
    text!("The new version skipped"),
    None,
);

pub(super) const HELD: &[&dyn Held] = &[
    at!(OPEN_IN_NEW_TAB, view.open_in_new_tab),
    at!(TABS_SLEEP, view.tab_sleep),
    at!(NEW_UNITS, new_units),
    flipped!(ASK_BEFORE_DISSOLVING, view.dissolve_without_warning),
    at!(LOOK_FOR_UPDATES, view.check_for_updates),
    at!(SKIPPED_UPDATE, view.skipped_update),
];
