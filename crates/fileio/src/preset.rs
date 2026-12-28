//! Preset files ([decision 0206](../../../docs/decisions/0206-presets-and-starting-layouts.md)):
//! brushes, a style (one paint layer or group, as a recipe) or a material
//! (its colour and all its layers, as a recipe) kept in a small file to
//! use in other projects or share.
//!
//! A preset is written as readable JSON. Paint layers and painted masks
//! keep their settings but not their pixels: the pixels belong to one
//! model's UVs, while fills, gradients, light and shade, and smart masks
//! are made again on whatever model the preset is used on.

use crate::limits::Bounded;
use crate::project::v64::{LayerV64, layer_from, layer_of};
pub use crate::project::v122::BrushForm;
use crate::project::v122::{TipV122, Tips, tips_from, tips_of};
pub use crate::project::v124::BrushGrow;
use paint::Layer;
use sculpt::Alpha;
use sculpt::alpha::Made;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use words::tr;

/// The extension of preset files, without the dot. Generic on purpose:
/// it doesn't name the app, so it survives a rename (RENAMING.md).
pub const PRESET_EXTENSION: &str = "paintpreset";

/// The largest preset file read, in bytes.
/// Brushes may bring the pictures of their tips.
pub const MAX_PRESET_FILE: u64 = 64 << 20;

/// The version of the preset format written. Newer files are refused
/// with a message rather than read wrongly.
///
/// Format 2 is format 1 with Colour change layers (decision 0348). A file
/// without one is still written as 1, so older apps read it.
///
/// Format 3 has brushes with a form or a picture for a tip (decision 0349),
/// which an older app would take for plain ones.
///
/// Format 4 has brushes whose dabs grow from the stroke (decision 0351),
/// which an older app would lay on it.
pub const PRESET_FORMAT: u32 = 4;

/// The most brushes one file holds.
pub const MAX_BRUSHES: usize = 200;

/// What a preset file holds, as the program uses it.
#[derive(Debug, Clone, PartialEq)]
pub enum Preset {
    /// Brushes, as the brush bar keeps them.
    Brushes {
        /// The brushes.
        brushes: Vec<BrushRecipe>,
        /// The person's own pictures their tips are.
        pictures: Vec<Arc<Alpha>>,
    },
    /// One layer or group, made at the size asked for.
    Style {
        /// The style's name.
        name: String,
        /// The layer.
        layer: Box<Layer>,
    },
    /// A material's colour and its layers, bottom first.
    Material {
        /// The material's name when it was saved (for the file's name).
        name: String,
        /// Its colour (red, green, blue, 0 to 1).
        colour: [f32; 3],
        /// Its layers, bottom first.
        layers: Vec<Layer>,
    },
}

/// One brush in a preset file: the same numbers the brush bar keeps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BrushRecipe {
    /// Its name.
    pub name: String,
    /// Its tip, by number (`paint::tip::Tip::index`).
    pub tip: u8,
    /// Hardness, 0 to 1.
    pub hardness: f32,
    /// Spacing, as a share of its width.
    pub spacing: f32,
    /// Flow, 0 to 1.
    pub flow: f32,
    /// Whether pressure changes the size, and its least share.
    #[serde(default)]
    pub size_pressure: Option<f32>,
    /// Whether pressure changes the flow, and its least share.
    #[serde(default)]
    pub flow_pressure: Option<f32>,
    /// What it does, by number (`paint::BrushKind::index`).
    #[serde(default)]
    pub kind: u8,
    /// How its dabs are laid on the surface, by number
    /// (`paint::Alignment::index`, decision 0217); none in files from
    /// before alignments (the brush then keeps the way in use).
    #[serde(default)]
    pub alignment: Option<u8>,
    /// How size and flow grow with the pressure, by number (decision
    /// 0337): 0 soft, 1 even, 2 firm; none in files from before.
    #[serde(default)]
    pub size_curve: Option<u8>,
    /// The same for the flow.
    #[serde(default)]
    pub flow_curve: Option<u8>,
    /// How flat it is, which way it lies and how its dabs vary (decision
    /// 0349); none for a plain one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<BrushForm>,
    /// The picture its tip is, if it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<TipRef>,
}

/// Which picture a brush's tip is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TipRef {
    /// One made in code, by its number (`sculpt::alpha::Made::index`).
    Made(u8),
    /// One of the person's own, by its key (`sculpt::Alpha::key`).
    Own(u64),
}

impl TipRef {
    /// How to name `picture`.
    pub fn of(picture: &Alpha) -> Self {
        match picture.made() {
            Some(made) => Self::Made(made.index()),
            None => Self::Own(picture.key()),
        }
    }

    /// The picture named, made in code or among `own`.
    pub fn find<'a>(self, own: impl IntoIterator<Item = &'a Arc<Alpha>>) -> Option<Arc<Alpha>> {
        match self {
            Self::Made(index) => Made::from_index(index).map(sculpt::alpha::made),
            Self::Own(key) => own.into_iter().find(|a| a.key() == key).cloned(),
        }
    }
}

/// The file as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct PresetFile {
    /// What it needs to be read ([`PRESET_FORMAT`] at most).
    format: u32,
    /// What it holds.
    #[serde(flatten)]
    content: Stored,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Stored {
    Brushes {
        brushes: Bounded<BrushRecipe>,
        #[serde(default = "Bounded::new", skip_serializing_if = "is_empty")]
        pictures: Bounded<TipV122>,
    },
    Style {
        name: String,
        layer: Box<LayerV64>,
    },
    Material {
        name: String,
        colour: [f32; 3],
        layers: Bounded<LayerV64>,
    },
}

fn is_empty(pictures: &Bounded<TipV122>) -> bool {
    pictures.is_empty()
}

/// `layer` as a recipe: its settings, without painted pixels or the
/// strokes that made them.
fn recipe_of(layer: &Layer) -> LayerV64 {
    let mut stored = layer_of(layer);
    strip(&mut stored);
    stored
}

fn strip(layer: &mut LayerV64) {
    layer.tiles = Bounded::new();
    layer.strokes = Bounded::new();
    // With nothing painted on it yet, a locked layer would take no paint.
    layer.locked = false;
    if let Some(mask) = &mut layer.mask {
        mask.tiles = Bounded::new();
        mask.strokes = Bounded::new();
        // (Touch-ups belong to the shape they were painted on.)
        mask.touch = None;
    }
    if let Some(channels) = &mut layer.channels {
        for part in [
            &mut channels.roughness,
            &mut channels.metal,
            &mut channels.glow,
            &mut channels.height,
        ]
        .into_iter()
        .flatten()
        {
            part.tiles = Bounded::new();
        }
    }
    // Seams belong to this project's shapes: a recipe keeps the width.
    if let Some(blend) = &mut layer.seam_blend {
        blend.seams = Bounded::new();
        blend.made = 0;
    }
    // A decal is a picture at one place on one object: the layer's other
    // settings are what is kept.
    layer.decal = None;
    if let Some(children) = &mut layer.children {
        children.0.retain(|c| c.decal.is_none());
        children.0.iter_mut().for_each(strip);
    }
}

/// Whether `layer`, or one in it, is a Colour change.
fn has_change(layer: &LayerV64) -> bool {
    let inside = layer.children.iter().flat_map(|c| c.0.iter());
    layer.change.is_some() || inside.into_iter().any(has_change)
}

/// The text of a preset file holding `preset`.
pub fn write_preset(preset: &Preset) -> String {
    let content = match preset {
        Preset::Brushes { brushes, pictures } => Stored::Brushes {
            brushes: Bounded(brushes.clone()),
            pictures: tips_of(pictures),
        },
        Preset::Style { name, layer } => Stored::Style {
            name: name.clone(),
            layer: Box::new(recipe_of(layer)),
        },
        Preset::Material {
            name,
            colour,
            layers,
        } => Stored::Material {
            name: name.clone(),
            colour: *colour,
            layers: {
                // (Without decals, as `strip` says.)
                let lasting = layers.iter().filter(|l| l.decal.is_none());
                Bounded(lasting.map(recipe_of).collect())
            },
        },
    };
    let changes = |some: bool| if some { 2 } else { 1 };
    let format = match &content {
        Stored::Brushes { brushes, .. } => {
            let formed = |b: &BrushRecipe| b.form.is_some() || b.picture.is_some();
            let grows = |b: &BrushRecipe| b.form.is_some_and(|f| f.grow.is_some());
            match brushes.iter().any(formed) {
                _ if brushes.iter().any(grows) => 4,
                true => 3,
                false => 1,
            }
        }
        Stored::Style { layer, .. } => changes(has_change(layer)),
        Stored::Material { layers, .. } => changes(layers.0.iter().any(has_change)),
    };
    let file = PresetFile { format, content };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// The preset in `bytes`, with its layers made `size` pixels across, or
/// why it can't be read.
pub fn read_preset(bytes: &[u8], size: u32) -> Result<Preset, String> {
    let unreadable = || tr("it isn't a preset file, or it is damaged").to_string();
    if bytes.len() as u64 > MAX_PRESET_FILE {
        return Err(tr("it is too large for a preset").to_string());
    }
    if paint::TextureSet::new(size).is_none() {
        return Err(unreadable());
    }
    // The format number first, so a newer file says so.
    #[derive(Deserialize)]
    struct Version {
        format: u32,
    }
    let version: Version = serde_json::from_slice(bytes).map_err(|_| unreadable())?;
    if version.format > PRESET_FORMAT {
        return Err(tr("it was made by a newer version of the app").to_string());
    }
    let file: PresetFile =
        crate::limits::within_budget(|| serde_json::from_slice(bytes)).map_err(|_| {
            if crate::limits::limit_hit() {
                tr(crate::limits::TOO_MUCH).to_string()
            } else {
                unreadable()
            }
        })?;
    let layer = |stored: LayerV64| -> Result<Layer, String> {
        let layer = layer_from(stored, (size, &Tips::default()), 0)?;
        if layer.is_valid() && layer.depth() < paint::set::MAX_DEPTH {
            Ok(layer)
        } else {
            Err(unreadable())
        }
    };
    let name_ok = |name: &str| name.chars().count() <= paint::set::MAX_NAME;
    match file.content {
        Stored::Brushes { brushes, pictures } => {
            if brushes.0.len() > MAX_BRUSHES || brushes.0.iter().any(|b| !name_ok(&b.name)) {
                return Err(unreadable());
            }
            let pictures = tips_from(pictures)?.into_pictures().collect();
            Ok(Preset::Brushes {
                brushes: brushes.0,
                pictures,
            })
        }
        Stored::Style {
            name,
            layer: stored,
        } => {
            if !name_ok(&name) {
                return Err(unreadable());
            }
            let layer = layer(*stored)?;
            if layer.count() > paint::set::MAX_LAYERS {
                return Err(unreadable());
            }
            Ok(Preset::Style {
                name,
                layer: Box::new(layer),
            })
        }
        Stored::Material {
            name,
            colour,
            layers: stored,
        } => {
            if !name_ok(&name) || !colour.iter().all(|c| (0.0..=1.0).contains(c)) {
                return Err(unreadable());
            }
            let layers = stored
                .0
                .into_iter()
                .map(layer)
                .collect::<Result<Vec<_>, _>>()?;
            let set = paint::TextureSet {
                size,
                layers: layers.clone(),
                realism: paint::channel::any_channels(&layers),
                glow_strength: 1.0,
                repeats: false,
            };
            if !set.is_valid() {
                return Err(unreadable());
            }
            Ok(Preset::Material {
                name,
                colour,
                layers,
            })
        }
    }
}

#[cfg(test)]
#[path = "preset_tests.rs"]
mod tests;
