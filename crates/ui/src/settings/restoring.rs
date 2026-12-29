//! Restore standard ([decision 0362](../../../../docs/decisions/0362-settings-faults-first.md)):
//! every setting in the window put back as the app comes, after a
//! question, and brought back again with Undo while the window is open.
//!
//! [`Kept`] is a copy of every setting. Its two functions name each part
//! of [`Values`] one by one, without a `..`, so a setting added to the
//! window and forgotten here doesn't compile: nine were missed before.

use super::{DisplayValues, LookValues, Values};
use crate::autosave::AutosaveSettings;
use crate::dialog;
use crate::script_commands::ScriptSettings;
use crate::selecting::SelectKeys;
use crate::text::tr;
use crate::theme::{self, Accent};
use crate::tool_menu::ToolMenuSettings;
use crate::transforming::SnapSettings;
use crate::undo_memory::UndoMemory;
use crate::units::Units;
use crate::viewport::{
    GridDetail, LayoutSwitch, LookChoice, SceneLook, Smoothing, SteadyFrames, TabPlacement,
    TabSleep,
};
use egui::{RichText, Ui};
use tools::NavigationSettings;

/// The button's name.
pub(crate) const RESTORE: &str = crate::text!("Restore standard");
/// The button that does it, once asked.
pub(crate) const RESTORE_ALL: &str = crate::text!("Restore all");
/// The way back afterwards.
pub(crate) const UNDO_RESTORE: &str = crate::text!("Undo restore");

/// Every setting the window changes, copied.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Kept {
    accent: Accent,
    interface_size: u32,
    new_units: Units,
    navigation: NavigationSettings,
    grid: GridDetail,
    select_visible_only: bool,
    layout_switch: LayoutSwitch,
    tab_placement: TabPlacement,
    open_in_new_tab: bool,
    tab_sleep: TabSleep,
    paint_tools_left: bool,
    leave_element_modes_when_empty: bool,
    select_keys: SelectKeys,
    snap: SnapSettings,
    undo_memory: UndoMemory,
    autosave: AutosaveSettings,
    tool_menu: ToolMenuSettings,
    dissolve_without_warning: bool,
    high_contrast: bool,
    check_for_updates: bool,
    skipped_update: Option<u32>,
    hide_cavity: bool,
    soft_corners: bool,
    hide_hard_edges: bool,
    show_seams: bool,
    show_normals: bool,
    show_collision: bool,
    show_triangles: bool,
    flat_from_dice: bool,
    look: LookChoice,
    custom_look: SceneLook,
    steady_frames: SteadyFrames,
    smoothing: Smoothing,
    /// The limits alone: scripts' keys and places on the palette aren't in
    /// this window.
    script_limits: (u32, u32),
}

impl Kept {
    /// The settings as the app comes, but for the colours of one's own
    /// look, which stay for when Custom is chosen again.
    pub(crate) fn standard(custom_look: SceneLook) -> Self {
        let scripts = ScriptSettings::default();
        let view = crate::viewport::ViewOptions::default();
        Self {
            accent: Accent::default(),
            interface_size: crate::interface_size::STANDARD,
            new_units: Units::default(),
            navigation: view.navigation,
            grid: view.grid_detail,
            select_visible_only: view.select_visible_only,
            layout_switch: view.layout_switch,
            tab_placement: view.tab_placement,
            open_in_new_tab: view.open_in_new_tab,
            tab_sleep: view.tab_sleep,
            paint_tools_left: view.paint_tools_left,
            leave_element_modes_when_empty: view.leave_element_modes_when_empty,
            select_keys: view.select_keys,
            snap: view.snap,
            undo_memory: UndoMemory::default(),
            autosave: AutosaveSettings::default(),
            tool_menu: ToolMenuSettings::default(),
            dissolve_without_warning: view.dissolve_without_warning,
            high_contrast: view.high_contrast,
            check_for_updates: view.check_for_updates,
            skipped_update: view.skipped_update,
            hide_cavity: view.hide_cavity,
            soft_corners: view.soft_corners,
            hide_hard_edges: view.hide_hard_edges,
            show_seams: view.show_seams,
            show_normals: view.show_normals,
            show_collision: view.show_collision,
            show_triangles: view.show_triangles,
            flat_from_dice: view.flat_from_dice,
            look: view.look,
            custom_look,
            steady_frames: view.steady_frames,
            smoothing: view.smoothing,
            script_limits: (scripts.time_seconds, scripts.memory_mb),
        }
    }

    /// The settings as they are.
    pub(crate) fn of(values: &Values<'_>) -> Self {
        // The project's units are the project's own; the rest left out are
        // what the window only shows.
        let Values {
            accent,
            interface_size,
            units: _,
            new_units,
            navigation,
            grid,
            select_visible_only,
            layout_switch,
            tab_placement,
            open_in_new_tab,
            tab_sleep,
            paint_tools_left,
            leave_element_modes_when_empty,
            select_keys,
            snap,
            undo_memory,
            history: _,
            autosave,
            autosave_folder: _,
            tool_menu,
            dissolve_without_warning,
            high_contrast,
            check_for_updates,
            update_status: _,
            skipped_update,
            display:
                DisplayValues {
                    hide_cavity,
                    soft_corners,
                    hide_hard_edges,
                    show_seams,
                    show_normals,
                    show_collision,
                    show_triangles,
                    flat_from_dice,
                },
            look: LookValues { choice, custom },
            steady_frames,
            smoothing,
            scripts,
        } = values;
        Self {
            accent: **accent,
            interface_size: **interface_size,
            new_units: **new_units,
            navigation: **navigation,
            grid: **grid,
            select_visible_only: **select_visible_only,
            layout_switch: **layout_switch,
            tab_placement: **tab_placement,
            open_in_new_tab: **open_in_new_tab,
            tab_sleep: **tab_sleep,
            paint_tools_left: **paint_tools_left,
            leave_element_modes_when_empty: **leave_element_modes_when_empty,
            select_keys: **select_keys,
            snap: **snap,
            undo_memory: **undo_memory,
            autosave: **autosave,
            tool_menu: **tool_menu,
            dissolve_without_warning: **dissolve_without_warning,
            high_contrast: **high_contrast,
            check_for_updates: **check_for_updates,
            skipped_update: **skipped_update,
            hide_cavity: **hide_cavity,
            soft_corners: **soft_corners,
            hide_hard_edges: **hide_hard_edges,
            show_seams: **show_seams,
            show_normals: **show_normals,
            show_collision: **show_collision,
            show_triangles: **show_triangles,
            flat_from_dice: **flat_from_dice,
            look: **choice,
            custom_look: **custom,
            steady_frames: **steady_frames,
            smoothing: **smoothing,
            script_limits: (scripts.time_seconds, scripts.memory_mb),
        }
    }

    /// Makes the settings these.
    pub(crate) fn put(self, values: &mut Values<'_>) {
        let Self {
            accent,
            interface_size,
            new_units,
            navigation,
            grid,
            select_visible_only,
            layout_switch,
            tab_placement,
            open_in_new_tab,
            tab_sleep,
            paint_tools_left,
            leave_element_modes_when_empty,
            select_keys,
            snap,
            undo_memory,
            autosave,
            tool_menu,
            dissolve_without_warning,
            high_contrast,
            check_for_updates,
            skipped_update,
            hide_cavity,
            soft_corners,
            hide_hard_edges,
            show_seams,
            show_normals,
            show_collision,
            show_triangles,
            flat_from_dice,
            look,
            custom_look,
            steady_frames,
            smoothing,
            script_limits,
        } = self;
        *values.accent = accent;
        *values.interface_size = interface_size;
        *values.new_units = new_units;
        *values.navigation = navigation;
        *values.grid = grid;
        *values.select_visible_only = select_visible_only;
        *values.layout_switch = layout_switch;
        *values.tab_placement = tab_placement;
        *values.open_in_new_tab = open_in_new_tab;
        *values.tab_sleep = tab_sleep;
        *values.paint_tools_left = paint_tools_left;
        *values.leave_element_modes_when_empty = leave_element_modes_when_empty;
        *values.select_keys = select_keys;
        *values.snap = snap;
        *values.undo_memory = undo_memory;
        *values.autosave = autosave;
        *values.tool_menu = tool_menu;
        *values.dissolve_without_warning = dissolve_without_warning;
        *values.high_contrast = high_contrast;
        *values.check_for_updates = check_for_updates;
        *values.skipped_update = skipped_update;
        *values.display.hide_cavity = hide_cavity;
        *values.display.soft_corners = soft_corners;
        *values.display.hide_hard_edges = hide_hard_edges;
        *values.display.show_seams = show_seams;
        *values.display.show_normals = show_normals;
        *values.display.show_collision = show_collision;
        *values.display.show_triangles = show_triangles;
        *values.display.flat_from_dice = flat_from_dice;
        *values.look.choice = look;
        *values.look.custom = custom_look;
        *values.steady_frames = steady_frames;
        *values.smoothing = smoothing;
        (values.scripts.time_seconds, values.scripts.memory_mb) = script_limits;
    }
}

/// Where restoring is: in the window's footer, on the left.
#[derive(Debug, Clone, Default)]
pub(crate) enum Restoring {
    /// The button waits.
    #[default]
    No,
    /// The question is asked.
    Asking,
    /// Done: what the settings were, to bring back.
    Done(Box<Kept>),
}

impl Restoring {
    /// Draws the button, the question or the way back, and does what is
    /// asked.
    pub(crate) fn show(&mut self, ui: &mut Ui, values: &mut Values<'_>) {
        let said = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).color(theme::TEXT_WEAK));
        };
        match self {
            Self::No => {
                if dialog::plain_button(ui, tr(RESTORE))
                    .on_hover_text(tr(
                        "Put every setting in this window back as it was when the app was new. It \
                         asks first. The panel layout, the project's own units and your Custom \
                         look's colours are kept.",
                    ))
                    .clicked()
                {
                    *self = Self::Asking;
                }
            }
            Self::Asking => {
                said(ui, tr("Put every setting back?"));
                let sure = dialog::plain_button(ui, tr(RESTORE_ALL)).on_hover_text(tr(
                    "On every page of this window. Undo restore brings them back while the window \
                     is open.",
                ));
                if sure.clicked() {
                    let before = Kept::of(values);
                    Kept::standard(before.custom_look).put(values);
                    *self = Self::Done(Box::new(before));
                } else if dialog::plain_button(ui, tr("Cancel")).clicked() {
                    *self = Self::No;
                }
            }
            Self::Done(before) => {
                let back = dialog::plain_button(ui, tr(UNDO_RESTORE)).on_hover_text(tr(
                    "Make every setting what it was before Restore standard, until this window is \
                     closed",
                ));
                if back.clicked() {
                    before.as_ref().clone().put(values);
                    *self = Self::No;
                } else {
                    said(ui, tr("Every setting is back to standard."));
                }
            }
        }
    }
}

#[cfg(test)]
impl Kept {
    /// Every setting as something else than it comes.
    pub(crate) fn all_changed() -> Self {
        Self {
            accent: Accent::Olive,
            interface_size: 110,
            new_units: Units::Centimetres,
            navigation: NavigationSettings {
                scheme: tools::Scheme::ALL[1],
                alt_everywhere: false,
                invert_orbit: true,
                around_cursor: false,
                show_pivot: false,
            },
            grid: GridDetail::TenCentimetres,
            select_visible_only: false,
            layout_switch: LayoutSwitch::SmallTabs,
            tab_placement: TabPlacement::OwnRow,
            open_in_new_tab: false,
            tab_sleep: TabSleep::Never,
            paint_tools_left: true,
            leave_element_modes_when_empty: true,
            select_keys: SelectKeys::CtrlFlips,
            snap: SnapSettings {
                on: true,
                angle: 30.0,
                ..SnapSettings::default()
            },
            undo_memory: UndoMemory::Unlimited,
            autosave: AutosaveSettings {
                on: false,
                minutes: 9,
                copies: 3,
            },
            tool_menu: ToolMenuSettings {
                show_keys: false,
                tap_to_open: false,
                quad_menu: false,
                ..ToolMenuSettings::default()
            },
            dissolve_without_warning: true,
            high_contrast: true,
            check_for_updates: false,
            skipped_update: Some(7),
            hide_cavity: true,
            soft_corners: true,
            hide_hard_edges: true,
            show_seams: true,
            show_normals: true,
            show_collision: true,
            show_triangles: true,
            flat_from_dice: true,
            look: LookChoice::Custom,
            custom_look: SceneLook::STUDIO,
            steady_frames: SteadyFrames::Always,
            smoothing: Smoothing::Off,
            script_limits: (60, 512),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that `$changed` and `$standard` differ in every field: one
    /// not named here doesn't compile.
    macro_rules! all_differ {
        ($changed:ident, $standard:ident, $($field:ident),* $(,)?) => {
            let Kept { $($field),* } = $changed;
            $(assert_ne!($field, $standard.$field, stringify!($field));)*
        };
    }

    #[test]
    fn the_changed_settings_are_all_changed() {
        let changed = Kept::all_changed();
        let standard = Kept::standard(SceneLook::default());
        all_differ!(
            changed,
            standard,
            accent,
            interface_size,
            new_units,
            navigation,
            grid,
            select_visible_only,
            layout_switch,
            tab_placement,
            open_in_new_tab,
            tab_sleep,
            paint_tools_left,
            leave_element_modes_when_empty,
            select_keys,
            snap,
            undo_memory,
            autosave,
            tool_menu,
            dissolve_without_warning,
            high_contrast,
            check_for_updates,
            skipped_update,
            hide_cavity,
            soft_corners,
            hide_hard_edges,
            show_seams,
            show_normals,
            show_collision,
            show_triangles,
            flat_from_dice,
            look,
            custom_look,
            steady_frames,
            smoothing,
            script_limits,
        );
    }
}
