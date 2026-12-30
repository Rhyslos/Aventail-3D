//! Baking and exporting: the last export's choices, set in its window
//! (decision 0122).

use crate::settings::held::Held;

/// What they are all called: the window's name.
const NAME: &str = crate::text!("Export");

pub(super) const HELD: &[&dyn Held] = &[
    remembered!("export.preset", NAME, export.preset),
    remembered!("export.format", NAME, export.format),
    remembered!("export.units", NAME, export.units),
    remembered!("export.up", NAME, export.up),
    remembered!("export.triangulate", NAME, export.triangulate),
    remembered!("export.lod_levels", NAME, export.lod_levels),
    remembered!("export.lod_chosen", NAME, export.lod_chosen),
    remembered!("export.textures", NAME, export.textures),
    remembered!("export.padding", NAME, export.padding),
    remembered!("export.packing", NAME, export.packing),
    remembered!("export.green_down", NAME, export.green_down),
    remembered!("export.crisp", NAME, export.crisp),
    remembered!("export.print_units", NAME, export.print_units),
    remembered!("export.merge", NAME, export.merge),
];
