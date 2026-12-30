//! UVs: what the UV tools are set to, in their own menus and here.

use super::{Page, PageOf, SectionOf};
use crate::settings::held::Held;
use crate::text;
use crate::workbench::{MAX_PADDING, PackQuality, STANDARD_PADDING, SeamHiding, UnwrapWay};
use config::{Setting, Unit};

/// Cut corners sharper than.
pub(crate) const CORNER_ANGLE: Setting<f32> = Setting::new(
    "uvs.seam_corner_angle",
    text!("Cut corners sharper than"),
    uv::seams::CORNER_ANGLE,
)
.within(0.0, 180.0)
.says(text!(
    "Edges where the surface bends more sharply get a seam"
))
.tip(text!(
    "A piece bent far round one edge stretches when laid flat. 180° cuts no corners."
))
.words(text!("angle limit sharp suggest seams smart"))
.unit(Unit::Sign(text!("°")))
.slider(0.0, 180.0, 1.0);
/// Cut along hard edges.
pub(crate) const HARD_EDGES: Setting<bool> = Setting::new(
    "uvs.seam_hard_edges",
    text!("Cut along hard edges"),
    true,
)
.says(text!("A normal map needs the UVs split there"))
.tip(text!(
    "Every hard edge gets a seam: a normal-map bake needs the UVs split wherever the shading \
         breaks. Off: only corners and what pieces need to lie flat."
))
.words(text!("sharp split suggest seams"));
/// Hide cuts.
pub(crate) const HIDING: Setting<SeamHiding> = Setting::new(
    "uvs.seam_hiding",
    text!("Hide cuts"),
    SeamHiding::BelowAndBehind,
)
.tip(text!(
    "Where cuts go that only make a piece lie flat (Suggest seams, and Unwrap on a closed piece)."
))
.words(text!("suggest seams place"));
/// Stretch budget for every piece.
pub(crate) const BUDGET_ON: Setting<bool> = Setting::new(
    "uvs.budget_on",
    text!("Stretch budget for every piece"),
    false,
)
.says(text!(
    "Pieces are cut further until they stretch less than this"
))
.tip(text!(
    "When on, Suggest seams and Unwrap cut each piece further, a slit at a time from its \
         worst place to its border, until no polygon is more than this many times off. Pieces \
         given a budget of their own (UV → Pieces → Stretch budget) keep theirs."
))
.words(text!("distortion limit"))
.rare();
/// The stretch budget.
pub(crate) const BUDGET: Setting<f32> =
    Setting::new("uvs.budget", text!("The stretch budget"), 2.0)
        .within(
            *scene::BUDGET_RANGE.start() as f64,
            *scene::BUDGET_RANGE.end() as f64,
        )
        .tip(text!("The most a polygon may be stretched or off in size."))
        .words(text!("distortion limit factor"))
        .unit(Unit::Sign(text!("×")))
        .slider(*scene::BUDGET_RANGE.start() as f64, 3.0, 0.05)
        .while_on(|s| s.get(&BUDGET_ON))
        .rare();
/// Unwrap method.
pub(crate) const METHOD: Setting<UnwrapWay> = Setting::new(
    "uvs.unwrap_method",
    text!("Unwrap method"),
    UnwrapWay::KeepShapes,
)
.tip(text!("How each piece is laid flat."))
.words(text!("lscm abf conformal angle based arap algorithm"));
/// Straighten strips when unwrapping.
pub(crate) const STRIPS: Setting<bool> = Setting::new(
    "uvs.straighten_strips",
    text!("Straighten strips when unwrapping"),
    true,
)
.tip(crate::workbench::STRAIGHT_STRIPS_HELP)
.words(text!("quads grid rectangular follow"));
/// Strip corners within.
pub(crate) const STRIP_ANGLE: Setting<f32> = Setting::new(
    "uvs.strip_angle",
    text!("Strip corners within"),
    uv::unwrap::SQUARE_WITHIN,
)
.within(0.0, uv::unwrap::MAX_STRIP_ANGLE as f64)
.tip(text!(
    "How far a quad's corners may be from square for its piece to count as a strip. Raise it \
         for strips round tight curves; lower it to straighten only truly square ones."
))
.words(text!("straighten quads angle"))
.unit(Unit::Sign(text!("° of square")))
.slider(0.0, uv::unwrap::MAX_STRIP_ANGLE as f64, 1.0)
.while_on(|s| s.get(&STRIPS))
.rare();
/// Unwrap as seams change.
pub(crate) const LIVE: Setting<bool> =
    Setting::new("uvs.live_unwrap", text!("Unwrap as seams change"), true)
        .tip(crate::workbench::LIVE_UNWRAP_HELP)
        .words(text!("live automatic update"));
/// Space between pieces.
pub(crate) const PADDING: Setting<u32> = Setting::new(
    "uvs.padding",
    text!("Space between pieces"),
    STANDARD_PADDING,
)
.within(0.0, MAX_PADDING as f64)
.says(text!(
    "Keeps colours from bleeding from one piece to the next"
))
.tip(text!(
    "The gap between pieces, in texture pixels (half of it to the square's edges). 16 px \
         suits a 2048 texture. Until you choose a gap yourself, a small texture with many pieces \
         gets 8 px, so they aren't squeezed."
))
.words(text!("padding margin gap island spacing gutter"))
.unit(Unit::Sign(text!(" px")))
.slider(0.0, 64.0, 1.0);
/// How finely pieces are fitted.
pub(crate) const FIT: Setting<PackQuality> = Setting::new(
    "uvs.pack_quality",
    text!("How finely pieces are fitted"),
    PackQuality::Standard,
)
.words(text!("pack quality precision tight"));
/// Turn pieces to fit.
pub(crate) const ROTATE: Setting<bool> =
    Setting::new("uvs.rotate", text!("Turn pieces to fit"), true)
        .tip(text!(
            "Pieces may be turned (lined up with the square, and a quarter turn) to fit better."
        ))
        .words(text!("rotate pack islands orientation"));
/// Stack identical pieces.
pub(crate) const STACK: Setting<bool> =
    Setting::new("uvs.stack", text!("Stack identical pieces"), false)
        .tip(text!(
            "Pieces of exactly the same shape share the same texture space."
        ))
        .words(text!("overlap similar copies pack"));
/// A texture per material.
pub(crate) const PER_MATERIAL: Setting<bool> =
    Setting::new("uvs.per_material", text!("A texture per material"), true)
        .tip(text!(
            "Each material's pieces fill a square of their own, as separate texture sets."
        ))
        .words(text!("pack texture set atlas"))
        .rare();
/// A texture per object.
pub(crate) const PER_OBJECT: Setting<bool> =
    Setting::new("uvs.per_object", text!("A texture per object"), false)
        .tip(text!("Each object's pieces fill a square of their own."))
        .words(text!("pack texture set atlas"))
        .rare();
/// Keep the grain.
pub(crate) const GRAIN: Setting<bool> = Setting::new("uvs.grain", text!("Keep the grain"), false)
    .says(text!(
        "Pieces are never turned, so wood and brick lie the same way"
    ))
    .tip(text!(
        "A piece's own grain setting (UV → Pieces → Packing for the selection) wins."
    ))
    .words(text!("pack rotate direction wood"))
    .rare();
/// Pack gives more texture where the player looks closest.
pub(crate) const PLAYER_TEXTURE: Setting<bool> = Setting::new(
    "uvs.player_texture",
    text!("Pack gives more texture where the player looks closest"),
    false,
)
.tip(text!(
    "The player's cameras are set in UV → Settings → Player view."
))
.words(text!("density resolution camera"))
.rare();
/// More texture where wear is painted.
pub(crate) const WEAR: Setting<bool> = Setting::new(
    "uvs.wear_texture",
    text!("More texture where wear is painted"),
    false,
)
.tip(text!(
    "Pieces with sharp outer edges and corners, where wear, chips and edge highlights get \
         painted, get up to half again as much texture across; flat pieces a little less."
))
.words(text!("density resolution edges pack"))
.rare();
/// How much Relax evens out.
pub(crate) const RELAX: Setting<u32> = Setting::new(
    "uvs.relax_steps",
    text!("How much Relax evens out"),
    uv::unwrap::RELAX_STEPS as u32,
)
.within(1.0, uv::unwrap::MAX_RELAX_STEPS as f64)
.tip(text!(
    "More steps even stretched UVs out further; a few just smooth them a little."
))
.words(text!("strength iterations minimize stretch smooth"))
.unit(Unit::Sign(text!(" steps")))
.slider(1.0, uv::unwrap::MAX_RELAX_STEPS as f64, 1.0);
/// Suggests seams.
pub(crate) const AUTO_SEAMS: Setting<bool> =
    Setting::new("uvs.auto_steps.seams", text!("Suggests seams"), true)
        .words(text!("auto-unwrap steps"));
/// Unwraps every object whole.
pub(crate) const AUTO_UNWRAP: Setting<bool> = Setting::new(
    "uvs.auto_steps.unwrap",
    text!("Unwraps every object whole"),
    true,
)
.words(text!("auto-unwrap steps"));
/// Straightens pieces made of quads.
pub(crate) const AUTO_STRAIGHTEN: Setting<bool> = Setting::new(
    "uvs.auto_steps.straighten",
    text!("Straightens pieces made of quads"),
    true,
)
.words(text!("auto-unwrap steps strips"));
/// Sets the project's texel density.
pub(crate) const AUTO_DENSITY: Setting<bool> = Setting::new(
    "uvs.auto_steps.density",
    text!("Sets the project's texel density"),
    true,
)
.words(text!("auto-unwrap steps pixels per metre"));
/// Packs every piece.
pub(crate) const AUTO_PACK: Setting<bool> =
    Setting::new("uvs.auto_steps.pack", text!("Packs every piece"), true)
        .words(text!("auto-unwrap steps"));
/// Makes lightmap UVs.
pub(crate) const AUTO_LIGHTMAP: Setting<bool> =
    Setting::new("uvs.auto_steps.lightmap", text!("Makes lightmap UVs"), true)
        .words(text!("auto-unwrap steps second"));
/// Whether how an unwrap was is kept by itself when it changes in a big way
/// (decision 0346).
pub(crate) const HISTORY_ON: Setting<bool> = Setting::new(
    "uvs.history.by_itself",
    text!("Keep old unwraps by itself"),
    true,
)
.says(text!("Each time you unwrap, pack or lay pieces out anew"))
.tip(text!(
    "Unwrap History keeps the unwrap and the painting as they were before a big change, in the \
     project. What you keep there yourself, and what going back \
     to a version replaces, is kept either way."
))
.words(text!("versions backup automatic undo project size"));
/// How many of those a project keeps.
pub(crate) const HISTORY_KEPT: Setting<u32> = Setting::new(
    "uvs.history.kept",
    text!("Old unwraps kept"),
    scene::MAX_AUTOMATIC as u32,
)
.within(1.0, scene::MAX_AUTOMATIC as f64)
.says(text!("The newest; fewer when they are big"))
.tip(text!(
    "Fewer make smaller project files. The next version kept lets the oldest ones go."
))
.words(text!("versions number history unwrap project size"))
.slider(1.0, scene::MAX_AUTOMATIC as f64, 1.0)
.while_on(|s| s.get(&HISTORY_ON));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Uvs,
    name: text!("UVs"),
    sections: &[
        SectionOf::new(
            text!("Seam suggestions"),
            &[
                at!(CORNER_ANGLE, uv.seam_corner_angle),
                at!(HARD_EDGES, uv.seam_hard_edges),
                at!(HIDING, uv.seam_hiding),
                at!(BUDGET_ON, uv.budget_on),
                at!(BUDGET, uv.budget),
            ],
        ),
        SectionOf::new(
            text!("Unwrapping"),
            &[
                at!(METHOD, uv.unwrap_method),
                at!(STRIPS, uv.straighten_strips),
                at!(LIVE, uv.live_unwrap),
                at!(STRIP_ANGLE, uv.strip_angle),
            ],
        ),
        SectionOf::new(
            text!("Packing"),
            &[
                at!(PADDING, uv.padding),
                at!(FIT, uv.pack_quality),
                at!(ROTATE, uv.rotate),
                at!(STACK, uv.stack),
                at!(PER_MATERIAL, uv.per_material),
                at!(PER_OBJECT, uv.per_object),
                at!(GRAIN, uv.grain),
                at!(PLAYER_TEXTURE, uv.player_texture),
                at!(WEAR, uv.wear_texture),
            ],
        ),
        SectionOf::new(text!("Relaxing"), &[at!(RELAX, uv.relax_steps)]),
        SectionOf::new(
            text!("What Auto-unwrap does"),
            &[
                at!(AUTO_SEAMS, uv.auto_steps.seams),
                at!(AUTO_UNWRAP, uv.auto_steps.unwrap),
                at!(AUTO_STRAIGHTEN, uv.auto_steps.straighten),
                at!(AUTO_DENSITY, uv.auto_steps.density),
                at!(AUTO_PACK, uv.auto_steps.pack),
                at!(AUTO_LIGHTMAP, uv.auto_steps.lightmap),
            ],
        ),
        SectionOf::new(
            text!("Unwrap History"),
            &[own!(HISTORY_ON), own!(HISTORY_KEPT)],
        ),
    ],
};

/// What the rest are all called: the name of UV → Settings.
const NAME: &str = crate::text!("UV settings");

/// What is chosen for the selection or the model at hand, in the UV menus.
pub(super) const REMEMBERED: &[&dyn Held] = &[
    remembered!("uvs.seam_balance", NAME, uv.seam_balance),
    remembered!("uvs.piece_budget", NAME, uv.piece_budget),
    remembered!("uvs.piece_method", NAME, uv.piece_method),
    remembered!("uvs.piece_strips", NAME, uv.piece_strips),
    remembered!("uvs.piece_density", NAME, uv.piece_density),
    remembered!("uvs.pack_region", NAME, uv.pack_region),
    remembered!("uvs.udim_tiles", NAME, uv.udim_tiles),
    remembered!("uvs.piece_group", NAME, uv.piece_group),
    remembered!("uvs.piece_grain", NAME, uv.piece_grain),
    remembered!("uvs.piece_scale", NAME, uv.piece_scale),
    remembered!("uvs.lightmap_size", NAME, uv.lightmap_size),
    remembered!("uvs.lightmap_padding", NAME, uv.lightmap_padding),
    remembered!("uvs.player", NAME, uv.player),
    remembered!("uvs.player_distance", NAME, uv.player_distance),
];
