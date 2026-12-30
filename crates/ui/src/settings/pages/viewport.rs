//! Viewport: its look, and what it draws over the shapes.

use super::{Extra, Page, PageOf, SectionOf};
use crate::settings::held::Held;
use crate::text;
use crate::viewport::chrome;
use crate::viewport::{Environment, GridDetail, LookChoice, MAX_EXPOSURE, SceneLook};
use config::{Setting, Settings, Unit};

/// How the viewport draws the scene (decision 0230).
pub(crate) const LOOK: Setting<LookChoice> = Setting::new(
    "viewport.look",
    text!("Look of the view"),
    LookChoice::Standard,
)
.says(text!("Its backdrop, grid and light"))
.words(text!(
    "background theme colour lighting studio dark light matcap backdrop"
));
/// How close the grid's lines are.
pub(crate) const GRID: Setting<GridDetail> =
    Setting::new("viewport.grid", text!("Grid lines"), GridDetail::Metre)
        .tip(text!(
            "Also stepped through with the grid button on the left palette."
        ))
        .words(text!("spacing size ground floor metre"));
/// Whether ridges are brightened and creases darkened (decision 0065).
pub(crate) const CAVITY: Setting<bool> = Setting::new("viewport.cavity", text!("Cavity"), true)
    .says(text!(
        "Ridges brighter and creases darker, so the form reads"
    ))
    .tip(chrome::CAVITY_EXPLANATION)
    .words(text!("curvature shading edges ridge valley"));
/// Whether surfaces are softly darkened where they meet (decision 0316).
pub(crate) const SOFT_CORNERS: Setting<bool> =
    Setting::new("viewport.soft_corners", text!("Soft corners"), false)
        .says(text!("Darker where surfaces meet and in deep folds"))
        .tip(chrome::SOFT_CORNERS_EXPLANATION)
        .words(text!("ambient occlusion ssao ao shadow"));
/// Whether hard edges are marked (decision 0053).
pub(crate) const HARD_EDGES: Setting<bool> =
    Setting::new("viewport.hard_edges", text!("Show hard edges"), true)
        .words(text!("sharp crease normals smoothing groups"));
/// Whether seams are marked (decision 0096).
pub(crate) const SEAMS: Setting<bool> =
    Setting::new("viewport.seams", text!("Show seams"), false).words(text!("uv cuts borders"));
/// Whether lines show which way polygons face (decision 0053).
pub(crate) const NORMALS: Setting<bool> =
    Setting::new("viewport.normals", text!("Show normals"), false)
        .says(text!(
            "A short line shows which way each selected polygon faces"
        ))
        .words(text!("face orientation flipped backface direction"))
        .rare();
/// Whether every object's collision is outlined (decision 0151).
pub(crate) const COLLISION: Setting<bool> =
    Setting::new("viewport.collision", text!("Show collision"), false)
        .says(text!(
            "Every object's collision, not only the selected ones'"
        ))
        .tip(chrome::COLLISION_HELP)
        .words(text!("physics collider hull"))
        .rare();
/// Whether the export's triangles are drawn (decision 0161).
pub(crate) const TRIANGLES: Setting<bool> =
    Setting::new("viewport.triangles", text!("Show triangles"), false)
        .says(text!("How the export cuts polygons for a game engine"))
        .tip(chrome::TRIANGLES_HELP)
        .words(text!("triangulation tris wire"))
        .rare();
/// Whether a click on the view dice makes the view orthographic (decision
/// 0084).
pub(crate) const FLAT_FROM_DICE: Setting<bool> = Setting::new(
    "viewport.flat_from_dice",
    text!("Clicking the view dice makes the view flat"),
    false,
)
.tip(chrome::FLAT_FROM_DICE_HELP)
.words(text!("orthographic perspective cube gizmo axis view"));
/// Whether four views are shown (F5).
pub(crate) const FOUR_VIEWS: Setting<bool> =
    Setting::new("view.four_views", chrome::FOUR_VIEWS_ENTRY, false)
        .says(text!("Perspective, top, front and right at once"))
        .words(text!("quad split layout panes"));
/// Whether a bake's seam trouble is marked (decision 0097).
pub(crate) const BAKE_SEAMS: Setting<bool> =
    Setting::new("view.bake_seams", chrome::BAKE_SEAMS_ENTRY, false)
        .says(text!("Where a normal map's bake would show a line"))
        .tip(chrome::BAKE_SEAMS_HELP)
        .words(text!("normal map hard edges baking"))
        .rare();
/// Whether each object's checker is numbered on its own.
pub(crate) const CHECKER_PER_OBJECT: Setting<bool> = Setting::new(
    "view.checker_per_object",
    chrome::CHECKER_PER_OBJECT_LABEL,
    false,
)
.words(text!("uv grid test texture"))
.rare();
/// How far the realistic preview's sun is turned.
pub(crate) const LIGHT_TURN: Setting<f32> =
    Setting::new("view.preview.light_turn", text!("The sun turned"), 0.0)
        .within(0.0, 360.0)
        .words(text!("light rotate hdri direction preview"))
        .unit(Unit::Sign(text!("°")))
        .slider(0.0, 360.0, 5.0)
        .rare();
/// What surrounds the model in the realistic preview.
pub(crate) const SURROUNDINGS: Setting<Environment> = Setting::new(
    "view.preview.surroundings",
    text!("Surroundings"),
    Environment::Studio,
)
.tip(text!(
    "What surrounds the model: the light it gets from all round and what shiny surfaces \
     reflect. Studio lights shows metal and gloss most clearly."
))
.words(text!("environment hdri world sky preview reflection"))
.rare();
/// How bright the realistic preview is, in stops.
pub(crate) const EXPOSURE: Setting<f32> =
    Setting::new("view.preview.exposure", text!("Exposure"), 0.0)
        .within(-MAX_EXPOSURE as f64, MAX_EXPOSURE as f64)
        .says(text!(
            "Each step up doubles the light, each step down halves it"
        ))
        .words(text!("brightness stops gamma preview"))
        .slider(-MAX_EXPOSURE as f64, MAX_EXPOSURE as f64, 0.5)
        .rare();

/// Whether one's own look is the one in use.
fn own_look(settings: &Settings) -> bool {
    settings.get(&LOOK) == LookChoice::Custom
}

/// Where it stands in the Settings window's search.
const IN_OWN_LOOK: &str = text!("In a look of your own: Look of the view → Custom");

/// `own_look!(TOP, "top", text!("…"), top, "words")`: one part of a look
/// of one's own. Its standard is the standard look's.
macro_rules! own_look {
    ($(#[$doc:meta])* $const:ident: $type:ty, $id:literal, $name:expr, $field:ident) => {
        $(#[$doc])*
        pub(crate) const $const: Setting<$type> =
            Setting::new($id, $name, SceneLook::STANDARD.$field)
                .says(IN_OWN_LOOK)
                .words(text!("custom look background gradient colour color light"))
                .while_on(own_look)
                .made();
    };
}

own_look!(/// The backdrop's colour at the top.
    TOP: [u8; 3], "viewport.own_look.top", text!("Backdrop at the top"), top);
own_look!(/// The backdrop's colour at the horizon.
    HORIZON: [u8; 3], "viewport.own_look.horizon", text!("Backdrop at the horizon"), horizon);
own_look!(/// The backdrop's colour at the bottom.
    BOTTOM: [u8; 3], "viewport.own_look.bottom", text!("Backdrop at the bottom"), bottom);
own_look!(/// Whether a line stands where the sky meets the ground.
    HORIZON_LINE: bool, "viewport.own_look.horizon_line", text!("Horizon line"), horizon_line);
own_look!(/// The grid's colour.
    GRID_COLOUR: [u8; 3], "viewport.own_look.grid", text!("Grid colour"), grid);
/// How strongly the grid is drawn: 1 is the Classic look's.
pub(crate) const GRID_STRENGTH: Setting<f32> = own_light(
    "viewport.own_look.grid_strength",
    text!("Grid strength"),
    SceneLook::STANDARD.grid_strength,
    4.0,
);
/// The key light, from the front, above and left.
pub(crate) const MAIN_LIGHT: Setting<f32> = own_light(
    "viewport.own_look.main_light",
    text!("Light from above"),
    SceneLook::STANDARD.main_light,
    2.0,
)
.tip(text!(
    "The key light, from the front, above and left: shapes show their form."
));
/// Light from where one looks.
pub(crate) const CAMERA_LIGHT: Setting<f32> = own_light(
    "viewport.own_look.camera_light",
    text!("Light from the camera"),
    SceneLook::STANDARD.camera_light,
    2.0,
)
.tip(text!(
    "Light from where you look: fronts read bright and flat."
));
/// A soft highlight.
pub(crate) const SHINE: Setting<f32> = own_light(
    "viewport.own_look.shine",
    text!("Shine"),
    SceneLook::STANDARD.shine,
    1.0,
)
.tip(text!(
    "A soft highlight where the light reflects towards you."
));
/// Whether each object has a soft shadow on the ground.
pub(crate) const SHADOWS: Setting<bool> = Setting::new(
    "viewport.own_look.shadows",
    text!("Soft shadows"),
    SceneLook::STANDARD.shadows,
)
.says(IN_OWN_LOOK)
.tip(text!("A soft shadow on the ground under each object."))
.words(text!("custom look contact shadow"))
.while_on(own_look)
.made();
/// How warm the light is, and how cool the shade.
pub(crate) const WARMTH: Setting<f32> = own_light(
    "viewport.own_look.warmth",
    text!("Warm light, cool shade"),
    SceneLook::STANDARD.warmth,
    1.0,
)
.tip(text!(
    "0 for white light; towards 1 the light warms and the shade turns blue."
));

/// Makes one's own look as `look` is.
pub(crate) fn start_from(settings: &mut Settings, look: &SceneLook) {
    for (setting, colour) in [
        (&TOP, look.top),
        (&HORIZON, look.horizon),
        (&BOTTOM, look.bottom),
        (&GRID_COLOUR, look.grid),
    ] {
        settings.set(setting, colour);
    }
    for (setting, strength) in [
        (&GRID_STRENGTH, look.grid_strength),
        (&MAIN_LIGHT, look.main_light),
        (&CAMERA_LIGHT, look.camera_light),
        (&SHINE, look.shine),
        (&WARMTH, look.warmth),
    ] {
        settings.set(setting, strength);
    }
    settings.set(&HORIZON_LINE, look.horizon_line);
    settings.set(&SHADOWS, look.shadows);
}

/// A number of one's own look, from nothing to `most`.
const fn own_light(id: &'static str, name: &'static str, standard: f32, most: f64) -> Setting<f32> {
    Setting::new(id, name, standard)
        .within(0.0, most)
        .says(IN_OWN_LOOK)
        .words(text!("custom look lighting"))
        .slider(0.0, most, 0.05)
        .while_on(own_look)
        .made()
}

/// What seeing the model as a player does is called.
const PLAYER: &str = text!("As the player will see it");
/// What the reference picture's place is called.
const REFERENCE: &str = text!("Reference picture");

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Viewport,
    name: text!("Viewport"),
    sections: &[
        SectionOf::new(text!("Look"), &[at!(LOOK, view.look)]),
        SectionOf {
            hides_when_off: true,
            extra: Some(Extra::StartLook),
            ..SectionOf::new(
                text!("Your own look"),
                &[
                    at!(TOP, view.custom_look.top),
                    at!(HORIZON, view.custom_look.horizon),
                    at!(BOTTOM, view.custom_look.bottom),
                    at!(HORIZON_LINE, view.custom_look.horizon_line),
                    at!(GRID_COLOUR, view.custom_look.grid),
                    at!(GRID_STRENGTH, view.custom_look.grid_strength),
                    at!(MAIN_LIGHT, view.custom_look.main_light),
                    at!(CAMERA_LIGHT, view.custom_look.camera_light),
                    at!(SHINE, view.custom_look.shine),
                    at!(WARMTH, view.custom_look.warmth),
                    at!(SHADOWS, view.custom_look.shadows),
                ],
            )
        },
        SectionOf::new(
            text!("Views"),
            &[
                at!(GRID, view.grid_detail),
                at!(FOUR_VIEWS, view.four_views),
                at!(FLAT_FROM_DICE, view.flat_from_dice),
            ],
        ),
        SectionOf::new(
            text!("Shown over shapes"),
            &[
                flipped!(CAVITY, view.hide_cavity),
                at!(SOFT_CORNERS, view.soft_corners),
                flipped!(HARD_EDGES, view.hide_hard_edges),
                at!(SEAMS, view.show_seams),
                at!(NORMALS, view.show_normals),
                at!(TRIANGLES, view.show_triangles),
                at!(COLLISION, view.show_collision),
                at!(BAKE_SEAMS, view.show_bake_seams),
                at!(CHECKER_PER_OBJECT, view.checker_per_object),
            ],
        ),
        SectionOf::new(
            text!("The Realistic preview's light"),
            &[
                at!(LIGHT_TURN, view.light_turn),
                at!(SURROUNDINGS, view.environment),
                at!(EXPOSURE, view.exposure),
            ],
        ),
    ],
};

/// What the Display menu and the shading button leave behind: it goes with
/// the model and the work at hand.
pub(super) const REMEMBERED: &[&dyn Held] = &[
    remembered!("view.shading", text!("Shading"), view.shading),
    remembered!("view.edges", text!("Edges"), view.show_edges),
    remembered!("view.surface", text!("Surface"), view.surface),
    remembered!("view.mip_level", text!("Mip level"), view.mip_level),
    remembered!(
        "view.paint_preview",
        text!("Paint preview"),
        view.paint_preview
    ),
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
