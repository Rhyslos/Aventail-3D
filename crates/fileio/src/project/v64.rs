//! Version 64 of the project file ([decision 0177](../../../../docs/decisions/0177-texture-painter-plan.md)):
//! version 63's, with the project's texture sets (`v43::ProjectV43::paint`,
//! stored as [`PaintV64`]): each material's painted layers, tile by tile,
//! leaving out tiles nobody painted. Files before version 64 hold none.
//!
//! An older app would drop the painting without a word on saving, so it
//! gets a version of its own: the older app says it needs updating
//! instead.

use super::v1::Problem;
use super::v122::Tips;
use crate::limits::Bounded;
use paint::{Blend, Content, Image, Layer, PaintStore, TILE_BYTES, TextureSet};
use scene::Document;
use serde::de::{SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::sync::Arc;
use words::tr;

/// The texture sets as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PaintV64 {
    /// Each material's texture set.
    pub(crate) sets: Bounded<SetV64>,
    /// The project's colour palettes (version 68).
    #[serde(default)]
    pub(crate) palettes: Option<Bounded<super::v68::PaletteV68>>,
    /// The picture to paint by (version 127).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reference: Option<super::v127::ReferenceV127>,
}

/// One material's texture set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct SetV64 {
    /// The material's name.
    pub(crate) material: String,
    /// Pixels across its textures.
    pub(crate) size: u32,
    /// Its layers, bottom first.
    pub(crate) layers: Bounded<LayerV64>,
    /// Whether it uses the realism channels (version 78).
    #[serde(default)]
    pub(crate) realism: bool,
    /// How bright its glow is (version 84; 1 before).
    #[serde(default = "glow_one")]
    pub(crate) glow_strength: f32,
    /// Whether it is a texture that tiles (version 127).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) repeats: bool,
}

/// A texture set's glow strength in files before version 84.
fn glow_one() -> f32 {
    1.0
}

/// One layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct LayerV64 {
    /// Its name.
    pub(crate) name: String,
    /// Whether it is mixed in.
    pub(crate) visible: bool,
    /// How much of it shows, 0 to 1.
    pub(crate) opacity: f32,
    /// How it mixes ([`Blend::index`]): 0 normal; from version 119 also 8
    /// soft light, 9 darken, 10 lighten, 11 colour dodge.
    pub(crate) blend: u8,
    /// Its painted tiles.
    pub(crate) tiles: Bounded<TileV64>,
    /// The strokes painted on it (version 65).
    #[serde(default = "Bounded::new")]
    pub(crate) strokes: Bounded<super::v65::StrokeV65>,
    /// Whether it is clipped to the layer below (version 66).
    #[serde(default)]
    pub(crate) clipped: bool,
    /// For a group, whether its layers are listed (version 66).
    #[serde(default)]
    pub(crate) expanded: bool,
    /// A fill layer's colour (version 66): then `tiles` is empty.
    #[serde(default)]
    pub(crate) fill: Option<[u8; 4]>,
    /// A group's layers, bottom first (version 66): then `tiles` is empty.
    #[serde(default)]
    pub(crate) children: Option<Bounded<LayerV64>>,
    /// Its mask (version 67).
    #[serde(default)]
    pub(crate) mask: Option<super::v67::MaskV67>,
    /// A gradient fill's settings (version 72): its tiles are made from
    /// them.
    #[serde(default)]
    pub(crate) gradient: Option<super::v72::GradientV72>,
    /// A light-and-shade layer's settings (version 74): its tiles are
    /// made from them.
    #[serde(default)]
    pub(crate) lighting: Option<super::v74::LightingV74>,
    /// The realism channels it changes (version 78).
    #[serde(default)]
    pub(crate) channels: Option<super::v78::ChannelsV78>,
    /// A material layer's settings (version 80): its tiles are made from
    /// them.
    #[serde(default)]
    pub(crate) material: Option<super::v80::MaterialFillV80>,
    /// A graph fill's settings (version 97): its tiles are made from them.
    #[serde(default)]
    pub(crate) graph: Option<super::v97::GraphFillV97>,
    /// A Seam blend layer's settings (version 111): its tiles are made
    /// from the layers under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) seam_blend: Option<super::v111::SeamBlendV111>,
    /// Whether its see-through part is locked (version 119).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) locked: bool,
    /// A Colour change layer's settings (version 121): then `tiles` is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) change: Option<super::v121::ColourChangeV121>,
    /// A decal's picture and where it lies (version 125): its tiles are made
    /// from them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) decal: Option<super::v125::DecalV125>,
}

/// One painted tile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TileV64 {
    /// Which tile, row by row from the top left.
    pub(crate) index: u32,
    /// Its pixels.
    pub(crate) pixels: TilePixels,
}

/// A tile's pixels: held, saved as one block of bytes (not a list of
/// numbers) and read only if it is exactly a tile's size; or, from version
/// 115, the tile's number in the part of the file that holds them
/// (`v115`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TilePixels {
    /// The pixels themselves, shared with the image they are in.
    Held(Arc<Vec<u8>>),
    /// Where they are stored.
    Stored(u32),
}

impl Serialize for TilePixels {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Held(pixels) => serializer.serialize_bytes(pixels),
            Self::Stored(number) => serializer.serialize_u32(*number),
        }
    }
}

impl<'de> Deserialize<'de> for TilePixels {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Pixels;

        impl<'de> Visitor<'de> for Pixels {
            type Value = TilePixels;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(tr("a tile's pixels"))
            }

            fn visit_u64<E: serde::de::Error>(self, number: u64) -> Result<TilePixels, E> {
                u32::try_from(number)
                    .map(TilePixels::Stored)
                    .map_err(|_| E::custom(tr("its painted textures are damaged")))
            }

            fn visit_bytes<E: serde::de::Error>(self, bytes: &[u8]) -> Result<TilePixels, E> {
                self.visit_byte_buf(bytes.to_vec())
            }

            fn visit_byte_buf<E: serde::de::Error>(self, bytes: Vec<u8>) -> Result<TilePixels, E> {
                if bytes.len() != TILE_BYTES {
                    return Err(E::custom(tr("a painted tile is the wrong size")));
                }
                if !crate::limits::spend(TILE_BYTES) {
                    return Err(E::custom(tr(crate::limits::TOO_MUCH)));
                }
                Ok(TilePixels::Held(Arc::new(bytes)))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<TilePixels, A::Error> {
                // Formats without byte blocks save the pixels as a list.
                let mut bytes = Vec::with_capacity(TILE_BYTES);
                while let Some(byte) = seq.next_element::<u8>()? {
                    if bytes.len() == TILE_BYTES {
                        return Err(serde::de::Error::custom(tr(
                            "a painted tile is the wrong size",
                        )));
                    }
                    bytes.push(byte);
                }
                self.visit_byte_buf(bytes)
            }
        }

        deserializer.deserialize_any(Pixels)
    }
}

/// The texture sets to store for `document`: `None` when there are none.
pub(crate) fn paint_of(document: &Document) -> Option<PaintV64> {
    let paint = document.scene().paint();
    if paint.is_empty() {
        return None;
    }
    let sets = paint
        .sets()
        .map(|(material, set)| SetV64 {
            material: material.to_string(),
            size: set.size,
            layers: set.layers.iter().map(layer_of).collect(),
            realism: set.realism,
            glow_strength: set.glow_strength,
            repeats: set.repeats,
        })
        .collect();
    Some(PaintV64 {
        sets,
        palettes: super::v68::palettes_of(paint.palettes()),
        reference: paint.reference().map(super::v127::reference_of),
    })
}

/// An image's painted tiles as stored.
pub(crate) fn tiles_of(image: &Image) -> Bounded<TileV64> {
    image
        .tiles()
        .iter()
        .enumerate()
        .filter_map(|(index, tile)| {
            Some(TileV64 {
                index: index as u32,
                pixels: TilePixels::Held(Arc::clone(tile.as_ref()?)),
            })
        })
        .collect()
}

/// An image `size` pixels across from stored tiles, checked: a tile out
/// of place or twice is damage.
pub(crate) fn image_from(tiles: Bounded<TileV64>, size: u32) -> Result<Image, Problem> {
    let damaged = || -> Problem { tr("its painted textures are damaged").into() };
    let mut image = Image::new(size).ok_or_else(damaged)?;
    let mut seen = vec![false; image.tile_count()];
    for tile in tiles {
        let index = tile.index as usize;
        if seen.get(index).is_none_or(|s| *s) {
            return Err(damaged());
        }
        seen[index] = true;
        // One still named by its number points at a tile the file hasn't.
        let TilePixels::Held(pixels) = tile.pixels else {
            return Err(damaged());
        };
        image.set_tile(index, Some(pixels));
    }
    Ok(image)
}

pub(crate) fn layer_of(layer: &Layer) -> LayerV64 {
    let tiles = layer.image().map(tiles_of).unwrap_or_else(Bounded::new);
    LayerV64 {
        name: layer.name.clone(),
        visible: layer.visible,
        opacity: layer.opacity,
        blend: layer.blend.index(),
        tiles,
        strokes: super::v65::strokes_of(&layer.strokes),
        clipped: layer.clipped,
        expanded: layer.expanded,
        fill: match &layer.content {
            Content::Fill(color) => Some(*color),
            _ => None,
        },
        children: layer
            .children()
            .map(|children| children.iter().map(layer_of).collect()),
        mask: layer.mask.as_ref().map(super::v67::mask_of),
        gradient: layer.gradient.as_ref().map(super::v72::gradient_of),
        lighting: layer.lighting.as_ref().map(super::v74::lighting_of),
        channels: super::v78::channels_of(&layer.channels),
        material: layer.material.as_ref().map(super::v80::material_of),
        graph: layer.graph.as_ref().map(super::v97::graph_fill_of),
        seam_blend: layer.seam_blend.as_ref().map(super::v111::seam_blend_of),
        locked: layer.locked,
        change: layer.colour_change().map(super::v121::change_of),
        decal: layer.decal.as_ref().map(super::v125::decal_of),
    }
}

/// `document` with the stored texture sets, checked: a set with an
/// unknown blend, a tile out of place or twice, a size or layer out of
/// range, or a material twice, is refused.
pub(crate) fn with_paint(
    document: Document,
    stored: Option<PaintV64>,
    tips: &Tips,
) -> Result<Document, Problem> {
    let Some(stored) = stored else {
        return Ok(document);
    };
    let damaged = || -> Problem { tr("its painted textures are damaged").into() };
    let mut paint = PaintStore::default();
    for set in stored.sets {
        if set.material.trim().is_empty() || paint.set(&set.material).is_some() {
            return Err(damaged());
        }
        let mut out = TextureSet::new(set.size).ok_or_else(damaged)?;
        out.realism = set.realism;
        out.glow_strength = set.glow_strength;
        out.repeats = set.repeats;
        for layer in set.layers {
            out.layers.push(layer_from(layer, (set.size, tips), 0)?);
        }
        if !out.is_valid() {
            return Err(damaged());
        }
        paint.put(&set.material, Some(Arc::new(out)));
    }
    if let Some(palettes) = stored.palettes {
        paint.set_palettes(super::v68::palettes_from(palettes)?);
    }
    if let Some(reference) = stored.reference {
        paint.set_reference(Some(super::v127::reference_from(reference)?));
    }
    Ok(document.with_paint(paint))
}

/// A stored layer, checked: tiles out of place or twice, a fill, group or
/// Colour change with tiles, a layer that is two of them, groups nested too deep, or an unknown blend mode, are
/// refused.
pub(crate) fn layer_from(
    layer: LayerV64,
    (size, tips): (u32, &Tips),
    depth: usize,
) -> Result<Layer, Problem> {
    let damaged = || -> Problem { tr("its painted textures are damaged").into() };
    let blend = Blend::from_index(layer.blend).ok_or_else(|| -> Problem {
        tr(
            "it uses a way of mixing paint layers this version doesn't know (made by a newer \
             version?)",
        )
        .into()
    })?;
    let content = match (layer.fill, layer.children, layer.change) {
        (None, None, Some(change)) => {
            if !layer.tiles.is_empty() {
                return Err(damaged());
            }
            let change = super::v121::change_from(change)?;
            Content::Change(paint::SharedChange::new(change))
        }
        (_, _, Some(_)) | (Some(_), Some(_), None) => return Err(damaged()),
        (Some(color), None, None) => {
            if !layer.tiles.is_empty() {
                return Err(damaged());
            }
            Content::Fill(color)
        }
        (None, Some(children), None) => {
            if !layer.tiles.is_empty() || depth + 1 >= paint::set::MAX_DEPTH {
                return Err(damaged());
            }
            let mut out = Vec::new();
            for child in children {
                out.push(layer_from(child, (size, tips), depth + 1)?);
            }
            Content::Group(out)
        }
        (None, None, None) => {
            let image = image_from(layer.tiles, size)?;
            Content::Paint(image)
        }
    };
    let channels = match layer.channels {
        Some(stored) => super::v78::channels_from(stored, &content, size)?,
        None => paint::Channels::default(),
    };
    Ok(Layer {
        name: layer.name,
        visible: layer.visible,
        opacity: layer.opacity,
        blend,
        clipped: layer.clipped,
        locked: layer.locked,
        expanded: layer.expanded,
        content,
        mask: layer
            .mask
            .map(|m| super::v67::mask_from(m, size, tips))
            .transpose()?,
        strokes: super::v65::strokes_from(layer.strokes, tips)?,
        gradient: layer.gradient.map(super::v72::gradient_from).transpose()?,
        lighting: layer.lighting.map(super::v74::lighting_from).transpose()?,
        material: layer.material.map(super::v80::material_from).transpose()?,
        graph: layer.graph.map(super::v97::graph_fill_from).transpose()?,
        seam_blend: layer
            .seam_blend
            .map(super::v111::seam_blend_from)
            .transpose()?,
        decal: layer
            .decal
            .map(|d| super::v125::decal_from(d, &tips.pictures))
            .transpose()?,
        channels,
        stencil: false,
    })
}
