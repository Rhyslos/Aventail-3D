//! UVs: what the UV tools are set to, in their own menus.

use crate::settings::held::Held;

/// What they are all called: the name of UV → Settings.
const NAME: &str = crate::text!("UV settings");

pub(super) const HELD: &[&dyn Held] = &[
    remembered!("uvs.live_unwrap", NAME, uv.live_unwrap),
    remembered!("uvs.straighten_strips", NAME, uv.straighten_strips),
    remembered!("uvs.padding", NAME, uv.padding),
    remembered!("uvs.rotate", NAME, uv.rotate),
    remembered!("uvs.stack", NAME, uv.stack),
    remembered!("uvs.per_material", NAME, uv.per_material),
    remembered!("uvs.per_object", NAME, uv.per_object),
    remembered!("uvs.unwrap_method", NAME, uv.unwrap_method),
    remembered!("uvs.strip_angle", NAME, uv.strip_angle),
    remembered!("uvs.seam_corner_angle", NAME, uv.seam_corner_angle),
    remembered!("uvs.seam_hard_edges", NAME, uv.seam_hard_edges),
    remembered!("uvs.seam_balance", NAME, uv.seam_balance),
    remembered!("uvs.seam_hiding", NAME, uv.seam_hiding),
    remembered!("uvs.relax_steps", NAME, uv.relax_steps),
    remembered!("uvs.pack_quality", NAME, uv.pack_quality),
    remembered!("uvs.budget_on", NAME, uv.budget_on),
    remembered!("uvs.budget", NAME, uv.budget),
    remembered!("uvs.piece_budget", NAME, uv.piece_budget),
    remembered!("uvs.piece_method", NAME, uv.piece_method),
    remembered!("uvs.piece_strips", NAME, uv.piece_strips),
    remembered!("uvs.piece_density", NAME, uv.piece_density),
    remembered!("uvs.grain", NAME, uv.grain),
    remembered!("uvs.pack_region", NAME, uv.pack_region),
    remembered!("uvs.udim_tiles", NAME, uv.udim_tiles),
    remembered!("uvs.piece_group", NAME, uv.piece_group),
    remembered!("uvs.piece_grain", NAME, uv.piece_grain),
    remembered!("uvs.piece_scale", NAME, uv.piece_scale),
    remembered!("uvs.lightmap_size", NAME, uv.lightmap_size),
    remembered!("uvs.lightmap_padding", NAME, uv.lightmap_padding),
    remembered!("uvs.auto_steps.seams", NAME, uv.auto_steps.seams),
    remembered!("uvs.auto_steps.unwrap", NAME, uv.auto_steps.unwrap),
    remembered!("uvs.auto_steps.straighten", NAME, uv.auto_steps.straighten),
    remembered!("uvs.auto_steps.density", NAME, uv.auto_steps.density),
    remembered!("uvs.auto_steps.pack", NAME, uv.auto_steps.pack),
    remembered!("uvs.auto_steps.lightmap", NAME, uv.auto_steps.lightmap),
    remembered!("uvs.player", NAME, uv.player),
    remembered!("uvs.player_distance", NAME, uv.player_distance),
    remembered!("uvs.player_texture", NAME, uv.player_texture),
    remembered!("uvs.wear_texture", NAME, uv.wear_texture),
];
