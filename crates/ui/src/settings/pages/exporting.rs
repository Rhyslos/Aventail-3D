//! Baking and exporting: what holds for every export, and the last one's
//! choices, set in its window (decision 0122).

use super::{Extra, Page, PageOf, SectionOf};
use crate::settings::held::Held;
use crate::text;
use config::{Setting, Unit};
use fileio::export::textures::{MAX_PADDING, STANDARD_PADDING};
use fileio::export::{PrintUnits, TextureFormat};

/// How painted textures go out (decision 0204).
pub(crate) const TEXTURES: Setting<TextureFormat> =
    Setting::new("export.textures", text!("Textures"), TextureFormat::Png)
        .tip(text!(
            "How your painted textures go out: inside a glTF file (always PNG, as glTF wants), \
             or beside an OBJ file and named in its materials."
        ))
        .words(text!("image format png tga maps"));
/// How far each piece's colours are spread past its edges.
pub(crate) const PADDING: Setting<u32> = Setting::new(
    "export.padding",
    text!("Space painted beyond pieces"),
    STANDARD_PADDING,
)
.within(0.0, MAX_PADDING as f64)
.says(text!(
    "Keeps the colour around a piece from showing at its seams"
))
.tip(text!(
    "How far each piece's colours are spread past its edges, so the game's smaller copies of the \
     texture don't pull in the colour around it. More helps textures seen from far away."
))
.words(text!("padding bleed margin dilation edge gutter bake"))
.unit(Unit::Sign(text!(" px")))
.slider(0.0, 32.0, 1.0);
/// Whether textures are read crisp, for pixel art (decision 0287).
pub(crate) const CRISP: Setting<bool> = Setting::new("export.crisp", text!("Crisp pixels"), false)
    .says(text!("Sharp squares in the game, for pixel art"))
    .words(text!("nearest filter pixel art interpolation"));
/// An STL file's units (decision 0298).
pub(crate) const PRINT_UNITS: Setting<PrintUnits> = Setting::new(
    "export.print_units",
    text!("An STL file's units"),
    PrintUnits::Millimetres,
)
.tip(text!("Millimetres is what every slicer reads."))
.words(text!("3d print slicer mm inches"));
/// Whether an STL file's shapes are merged into one solid first.
pub(crate) const MERGE: Setting<bool> = Setting::new(
    "export.merge",
    text!("Merge the shapes into one solid"),
    true,
)
.words(text!("3d print union boolean stl"));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Exporting,
    name: text!("Baking and exporting"),
    sections: &[
        SectionOf::new(
            text!("Exported textures"),
            &[
                at!(TEXTURES, export.textures),
                at!(PADDING, export.padding),
                at!(CRISP, export.crisp),
            ],
        ),
        SectionOf {
            extra: Some(Extra::LastExport),
            ..SectionOf::new(
                text!("For 3D printing"),
                &[
                    at!(PRINT_UNITS, export.print_units),
                    at!(MERGE, export.merge),
                ],
            )
        },
    ],
};

/// What they are all called: the window's name.
const NAME: &str = crate::text!("Export");

pub(super) const REMEMBERED: &[&dyn Held] = &[
    remembered!("export.preset", NAME, export.preset),
    remembered!("export.format", NAME, export.format),
    remembered!("export.units", NAME, export.units),
    remembered!("export.up", NAME, export.up),
    remembered!("export.triangulate", NAME, export.triangulate),
    remembered!("export.lod_levels", NAME, export.lod_levels),
    remembered!("export.lod_chosen", NAME, export.lod_chosen),
    remembered!("export.packing", NAME, export.packing),
    remembered!("export.green_down", NAME, export.green_down),
];
