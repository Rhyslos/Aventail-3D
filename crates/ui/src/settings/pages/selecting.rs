//! Selecting and snapping.

use crate::selecting::SelectKeys;
use crate::settings::held::Held;
use crate::text;
use config::Setting;

/// Whether box, lasso and brush select only what can be seen (decision
/// 0126).
pub(crate) const VISIBLE_ONLY: Setting<bool> =
    Setting::new("selecting.visible_only", text!("Select only visible"), true);
/// Whether an empty selection goes back to the Model mode (decision 0175).
pub(crate) const LEAVE_WHEN_EMPTY: Setting<bool> = Setting::new(
    "selecting.leave_when_empty",
    text!("Back to the Model mode when nothing is selected"),
    false,
);
/// Which keys add to and take from the selection (decision 0029).
pub(crate) const KEYS: Setting<SelectKeys> = Setting::new(
    "selecting.keys",
    text!("Selection keys"),
    SelectKeys::CtrlAddsShiftRemoves,
);
/// Whether moving, turning and scaling snap (decision 0030).
pub(crate) const SNAPPING: Setting<bool> = Setting::new("snapping.on", text!("Snapping on"), false);
/// Whether Ctrl turns snapping round for one drag.
pub(crate) const CTRL_FLIPS: Setting<bool> = Setting::new(
    "snapping.ctrl_flips",
    text!("Holding Ctrl while dragging flips snapping for that drag"),
    true,
);
/// Whether moves snap to points.
pub(crate) const SNAP_POINTS: Setting<bool> =
    Setting::new("snapping.points", text!("Snap to points"), true);
/// Whether moves snap to edges.
pub(crate) const SNAP_EDGES: Setting<bool> =
    Setting::new("snapping.edges", text!("Snap to edges"), true);
/// Whether moves snap to polygons.
pub(crate) const SNAP_POLYGONS: Setting<bool> =
    Setting::new("snapping.polygons", text!("Snap to polygons"), true);
/// Whether moves snap to the grid's lines.
pub(crate) const SNAP_GRID: Setting<bool> =
    Setting::new("snapping.grid", text!("Snap to the grid lines"), true);
/// Whether moves snap to the project's kit grid (decision 0160).
pub(crate) const SNAP_KIT_GRID: Setting<bool> =
    Setting::new("snapping.kit_grid", crate::kit::KIT_SNAP_LABEL, false);
/// What turns snap to, in degrees.
pub(crate) const SNAP_ANGLE: Setting<f32> =
    Setting::new("snapping.angle", text!("Turns snap every"), 15.0).within(1.0, 90.0);
/// What scaling snaps to: 0.1 is 10%.
pub(crate) const SNAP_SCALE: Setting<f32> =
    Setting::new("snapping.scale", text!("Scaling snaps every"), 0.1).within(0.01, 1.0);

pub(super) const HELD: &[&dyn Held] = &[
    at!(VISIBLE_ONLY, view.select_visible_only),
    at!(LEAVE_WHEN_EMPTY, view.leave_element_modes_when_empty),
    at!(KEYS, view.select_keys),
    at!(SNAPPING, view.snap.on),
    at!(CTRL_FLIPS, view.snap.ctrl_flips),
    at!(SNAP_POINTS, view.snap.points),
    at!(SNAP_EDGES, view.snap.edges),
    at!(SNAP_POLYGONS, view.snap.polygons),
    at!(SNAP_GRID, view.snap.grid),
    at!(SNAP_KIT_GRID, view.snap.kit_grid),
    at!(SNAP_ANGLE, view.snap.angle),
    at!(SNAP_SCALE, view.snap.scale),
    // What the palettes and Symmetry's list leave behind.
    remembered!(
        "moving.texture_lock",
        text!("Texture lock"),
        view.texture_lock
    ),
    remembered!("moving.axes", text!("World or object axes"), view.axes),
    remembered!("symmetry.axes", text!("Symmetry"), view.symmetry.axes),
    remembered!("symmetry.offset", text!("Symmetry"), view.symmetry.offset),
    remembered!(
        "symmetry.weld_distance",
        text!("Symmetry"),
        view.symmetry.weld_distance
    ),
];
