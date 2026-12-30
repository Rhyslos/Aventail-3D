//! Viewport: its look, and what it draws over the shapes.

use crate::settings::held::Held;
use crate::text;
use crate::viewport::{GridDetail, LookChoice};
use config::Setting;

/// How the viewport draws the scene (decision 0230).
pub(crate) const LOOK: Setting<LookChoice> =
    Setting::new("viewport.look", text!("Look"), LookChoice::Standard);
/// How close the grid's lines are.
pub(crate) const GRID: Setting<GridDetail> =
    Setting::new("viewport.grid", text!("Grid lines"), GridDetail::Metre);
/// Whether ridges are brightened and creases darkened (decision 0065).
pub(crate) const CAVITY: Setting<bool> = Setting::new("viewport.cavity", text!("Cavity"), true);
/// Whether surfaces are softly darkened where they meet (decision 0316).
pub(crate) const SOFT_CORNERS: Setting<bool> =
    Setting::new("viewport.soft_corners", text!("Soft corners"), false);
/// Whether hard edges are marked (decision 0053).
pub(crate) const HARD_EDGES: Setting<bool> =
    Setting::new("viewport.hard_edges", text!("Show hard edges"), true);
/// Whether seams are marked (decision 0096).
pub(crate) const SEAMS: Setting<bool> = Setting::new("viewport.seams", text!("Show seams"), false);
/// Whether lines show which way polygons face (decision 0053).
pub(crate) const NORMALS: Setting<bool> =
    Setting::new("viewport.normals", text!("Show normals"), false);
/// Whether every object's collision is outlined (decision 0151).
pub(crate) const COLLISION: Setting<bool> =
    Setting::new("viewport.collision", text!("Show collision"), false);
/// Whether the export's triangles are drawn (decision 0161).
pub(crate) const TRIANGLES: Setting<bool> =
    Setting::new("viewport.triangles", text!("Show triangles"), false);
/// Whether a click on the view dice makes the view orthographic (decision
/// 0084).
pub(crate) const FLAT_FROM_DICE: Setting<bool> = Setting::new(
    "viewport.flat_from_dice",
    text!("Switch to orthographic when clicking the dice"),
    false,
);

/// What the colours and lights of one's own look are called.
const OWN_LOOK: &str = text!("Your own look");
/// What the realistic preview's light is called.
const PREVIEW: &str = text!("Realistic preview");
/// What seeing the model as a player does is called.
const PLAYER: &str = text!("As the player will see it");
/// What the reference picture's place is called.
const REFERENCE: &str = text!("Reference picture");

pub(super) const HELD: &[&dyn Held] = &[
    at!(LOOK, view.look),
    at!(GRID, view.grid_detail),
    flipped!(CAVITY, view.hide_cavity),
    at!(SOFT_CORNERS, view.soft_corners),
    flipped!(HARD_EDGES, view.hide_hard_edges),
    at!(SEAMS, view.show_seams),
    at!(NORMALS, view.show_normals),
    at!(COLLISION, view.show_collision),
    at!(TRIANGLES, view.show_triangles),
    at!(FLAT_FROM_DICE, view.flat_from_dice),
    // One's own look: Restore standard keeps its colours.
    remembered!("viewport.own_look.top", OWN_LOOK, view.custom_look.top),
    remembered!(
        "viewport.own_look.horizon",
        OWN_LOOK,
        view.custom_look.horizon
    ),
    remembered!(
        "viewport.own_look.bottom",
        OWN_LOOK,
        view.custom_look.bottom
    ),
    remembered!(
        "viewport.own_look.horizon_line",
        OWN_LOOK,
        view.custom_look.horizon_line
    ),
    remembered!("viewport.own_look.grid", OWN_LOOK, view.custom_look.grid),
    remembered!(
        "viewport.own_look.grid_strength",
        OWN_LOOK,
        view.custom_look.grid_strength
    ),
    remembered!(
        "viewport.own_look.main_light",
        OWN_LOOK,
        view.custom_look.main_light
    ),
    remembered!(
        "viewport.own_look.camera_light",
        OWN_LOOK,
        view.custom_look.camera_light
    ),
    remembered!("viewport.own_look.shine", OWN_LOOK, view.custom_look.shine),
    remembered!(
        "viewport.own_look.shadows",
        OWN_LOOK,
        view.custom_look.shadows
    ),
    remembered!(
        "viewport.own_look.warmth",
        OWN_LOOK,
        view.custom_look.warmth
    ),
    // What the Display menu and the shading button leave behind.
    remembered!("view.four_views", text!("Four views"), view.four_views),
    remembered!("view.shading", text!("Shading"), view.shading),
    remembered!("view.edges", text!("Edges"), view.show_edges),
    remembered!("view.surface", text!("Surface"), view.surface),
    remembered!("view.bake_seams", text!("Bake seams"), view.show_bake_seams),
    remembered!(
        "view.checker_per_object",
        text!("Numbered checker per object"),
        view.checker_per_object
    ),
    remembered!("view.mip_level", text!("Mip level"), view.mip_level),
    remembered!(
        "view.paint_grid",
        text!("Grid on the Paint page"),
        view.paint_grid
    ),
    remembered!(
        "view.paint_preview",
        text!("Paint preview"),
        view.paint_preview
    ),
    remembered!("view.preview.light_turn", PREVIEW, view.light_turn),
    remembered!("view.preview.surroundings", PREVIEW, view.environment),
    remembered!("view.preview.exposure", PREVIEW, view.exposure),
    remembered!("view.player.distance", PLAYER, view.player.distance),
    remembered!(
        "view.player.screen_height",
        PLAYER,
        view.player.screen_height
    ),
    remembered!(
        "view.player.field_of_view",
        PLAYER,
        view.player.field_of_view
    ),
    remembered!("view.reference.hidden", REFERENCE, view.reference.hidden),
    remembered!("view.reference.right", REFERENCE, view.reference.right),
    remembered!("view.reference.bottom", REFERENCE, view.reference.bottom),
    remembered!("view.reference.width", REFERENCE, view.reference.width),
];
