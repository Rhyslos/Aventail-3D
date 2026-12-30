//! Selecting and snapping.

use super::{Page, PageOf, SectionOf};
use crate::settings::held::Held;
use crate::text;
use crate::transforming::Axes;
use config::{Setting, Unit};

/// Whether box, lasso and brush select only what can be seen (decision
/// 0126).
pub(crate) const VISIBLE_ONLY: Setting<bool> =
    Setting::new("selecting.visible_only", text!("Select only visible"), true)
        .says(text!(
            "Boxes, lassos and the brush pass over what lies behind"
        ))
        .tip(crate::workbench::VISIBLE_ONLY_HELP)
        .words(text!("xray through occlude backface limit"));
/// Whether an empty selection goes back to the Model mode (decision 0175).
pub(crate) const LEAVE_WHEN_EMPTY: Setting<bool> = Setting::new(
    "selecting.leave_when_empty",
    text!("Back to the Model mode when nothing is selected"),
    false,
)
.tip(text!(
    "Off (standard): with nothing selected in the Points, Edges or Polygons mode, click a shape \
     to select it and carry on in the mode. On: selecting nothing there goes back to the Model \
     mode, where a click selects a shape."
))
.words(text!("deselect empty click object mode"));
/// Whether moving, turning and scaling snap (decision 0030).
pub(crate) const SNAPPING: Setting<bool> = Setting::new("snapping.on", text!("Snapping on"), false)
    .tip(text!(
        "While moving, rotating and scaling. The snapping button on the top palette turns it on \
         and off."
    ))
    .words(text!("magnet snap move rotate scale"));
/// Whether Ctrl turns snapping round for one drag.
pub(crate) const CTRL_FLIPS: Setting<bool> = Setting::new(
    "snapping.ctrl_flips",
    text!("Holding Ctrl while dragging flips snapping"),
    true,
)
.says(text!("For that drag only"))
.tip(text!("Off: only the button turns snapping on and off."))
.words(text!("magnet modifier temporary"))
.rare();
/// Whether moves snap to points.
pub(crate) const SNAP_POINTS: Setting<bool> =
    Setting::new("snapping.points", text!("Snap to points"), true)
        .words(text!("magnet vertex vertices faces surface target"));
/// Whether moves snap to edges.
pub(crate) const SNAP_EDGES: Setting<bool> =
    Setting::new("snapping.edges", text!("Snap to edges"), true)
        .words(text!("magnet vertex vertices faces surface target"));
/// Whether moves snap to polygons.
pub(crate) const SNAP_POLYGONS: Setting<bool> =
    Setting::new("snapping.polygons", text!("Snap to polygons"), true)
        .words(text!("magnet vertex vertices faces surface target"));
/// Whether moves snap to the grid's lines.
pub(crate) const SNAP_GRID: Setting<bool> =
    Setting::new("snapping.grid", text!("Snap to the grid lines"), true)
        .tip(text!(
            "The lines shown: every 1 m, 50 cm or 10 cm, as the grid button is set."
        ))
        .words(text!("magnet increment"));
/// Whether moves snap to the project's kit grid (decision 0160).
pub(crate) const SNAP_KIT_GRID: Setting<bool> =
    Setting::new("snapping.kit_grid", crate::kit::KIT_SNAP_LABEL, false)
        .says(text!(
            "The project's own grid, for pieces that fit together"
        ))
        .tip(crate::kit::KIT_SNAP_HELP)
        .words(text!("magnet modular tile"));
/// What turns snap to, in degrees.
pub(crate) const SNAP_ANGLE: Setting<f32> =
    Setting::new("snapping.angle", text!("Turns snap every"), 15.0)
        .within(1.0, 90.0)
        .words(text!("rotate angle increment degrees"))
        .unit(Unit::Sign(text!("°")))
        .slider(5.0, 90.0, 5.0);
/// What scaling snaps to: 0.1 is 10%.
pub(crate) const SNAP_SCALE: Setting<f32> =
    Setting::new("snapping.scale", text!("Scaling snaps every"), 0.1)
        .within(0.01, 1.0)
        .words(text!("size resize increment percent"))
        .unit(Unit::Share)
        .slider(0.05, 1.0, 0.05);
/// Whether a texture stays put while its shape moves.
pub(crate) const TEXTURE_LOCK: Setting<bool> =
    Setting::new("moving.texture_lock", text!("Texture lock"), false)
        .says(text!(
            "Points you move leave the texture where it is on the surface"
        ))
        .words(text!("uv preserve keep correct slide"));
/// Which way the gizmo points.
pub(crate) const AXES: Setting<Axes> =
    Setting::new("moving.axes", text!("The gizmo's axes"), Axes::World)
        .tip(text!("Also the axes button on the top palette."))
        .words(text!(
            "local global orientation space coordinate world object gimbal"
        ));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Selecting,
    name: text!("Selecting and snapping"),
    sections: &[
        SectionOf::new(
            text!("Selecting"),
            &[
                at!(VISIBLE_ONLY, view.select_visible_only),
                at!(LEAVE_WHEN_EMPTY, view.leave_element_modes_when_empty),
            ],
        ),
        SectionOf::new(
            text!("Snapping"),
            &[
                at!(SNAPPING, view.snap.on),
                at!(SNAP_POINTS, view.snap.points),
                at!(SNAP_EDGES, view.snap.edges),
                at!(SNAP_POLYGONS, view.snap.polygons),
                at!(SNAP_GRID, view.snap.grid),
                at!(SNAP_KIT_GRID, view.snap.kit_grid),
                at!(SNAP_ANGLE, view.snap.angle),
                at!(SNAP_SCALE, view.snap.scale),
                at!(CTRL_FLIPS, view.snap.ctrl_flips),
            ],
        ),
        SectionOf::new(
            text!("Moving things"),
            &[at!(TEXTURE_LOCK, view.texture_lock), at!(AXES, view.axes)],
        ),
    ],
};

/// What Symmetry's list leaves behind: it goes with the model at hand.
pub(super) const REMEMBERED: &[&dyn Held] = &[
    remembered!("symmetry.axes", text!("Symmetry"), view.symmetry.axes),
    remembered!("symmetry.offset", text!("Symmetry"), view.symmetry.offset),
    remembered!(
        "symmetry.weld_distance",
        text!("Symmetry"),
        view.symmetry.weld_distance
    ),
];
