//! Version 125 of the project file ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)):
//! version 124's, with decals (`v64::LayerV64::decal`): where each lies on
//! its object, and which picture it is. The pictures are kept once each,
//! beside the scene (`v43::ProjectV43::pictures`), however many decals show
//! them. A decal's pixels are stored with its layer as any paint is, so it
//! shows at once.
//!
//! An older app would open a decal as a plain paint layer, and it could
//! never be moved again after saving, so the version goes up.

use super::v1::Problem;
use super::v107::PackedBytes;
use crate::limits::Bounded;
use glam::{Vec2, Vec3};
use paint::picture::MOST_ACROSS;
use paint::{Decal, Layer, Picture};
use scene::Document;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use words::tr;

/// How hard zstd works on a picture.
const PACK_LEVEL: i32 = 3;

/// The most pictures a file holds.
const MOST: usize = 2048;

/// A decal as stored.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct DecalV125 {
    /// Its picture, by its key.
    pub(crate) picture: u64,
    /// The object it lies on, by its id.
    pub(crate) object: u64,
    /// Its middle in the object's own space, which way the surface faces
    /// there and which way the picture's right points.
    pub(crate) at: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) across: [f32; 3],
    /// Half its width and height in centimetres, and the object's scale
    /// when it was laid.
    pub(crate) half: [f32; 2],
    pub(crate) scale: [f32; 3],
    /// Whether it lies flat over the surface, not wrapped round it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) flat: bool,
}

/// A picture in colour, as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct PictureV125 {
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// Four bytes a pixel (RGBA), packed with zstd.
    pub(crate) packed: PackedBytes,
}

/// The pictures a file holds, by their keys.
pub(crate) type Pictures = HashMap<u64, Picture>;

/// `decal` as stored.
pub(crate) fn decal_of(decal: &Decal) -> DecalV125 {
    DecalV125 {
        picture: decal.picture.key(),
        object: decal.object,
        at: decal.at.to_array(),
        normal: decal.normal.to_array(),
        across: decal.across.to_array(),
        half: decal.half.to_array(),
        scale: decal.scale.to_array(),
        flat: decal.flat,
    }
}

/// The stored decal, checked: one of a picture the file hasn't, or with
/// numbers out of range, is damage.
pub(crate) fn decal_from(stored: DecalV125, pictures: &Pictures) -> Result<Decal, Problem> {
    let damaged = || -> Problem { tr("its painted textures are damaged").into() };
    let decal = Decal {
        picture: pictures.get(&stored.picture).cloned().ok_or_else(damaged)?,
        object: stored.object,
        at: Vec3::from_array(stored.at),
        normal: Vec3::from_array(stored.normal),
        across: Vec3::from_array(stored.across),
        half: Vec2::from_array(stored.half),
        scale: Vec3::from_array(stored.scale),
        flat: stored.flat,
    };
    decal.is_valid().then_some(decal).ok_or_else(damaged)
}

/// `picture` as stored.
pub(crate) fn picture_of(picture: &Picture) -> PictureV125 {
    let (width, height) = picture.size();
    let packed = zstd::bulk::compress(picture.rgba(), PACK_LEVEL);
    PictureV125 {
        width,
        height,
        packed: PackedBytes(packed.unwrap_or_default()),
    }
}

/// The pictures of the decals on `layers` and in them, each once, into
/// `out`.
fn pictures_on(layers: &[Layer], seen: &mut BTreeSet<u64>, out: &mut Bounded<PictureV125>) {
    for layer in layers {
        if let Some(decal) = &layer.decal
            && seen.insert(decal.picture.key())
        {
            out.0.push(picture_of(&decal.picture));
        }
        pictures_on(layer.children().map_or(&[], Vec::as_slice), seen, out);
    }
}

/// The pictures of every decal of `document`, on its layers and in its
/// versions of the unwrap, as stored.
pub(crate) fn pictures_in(document: &Document) -> Bounded<PictureV125> {
    let (mut seen, mut out) = (BTreeSet::new(), Bounded::new());
    for (_, set) in document.scene().paint().sets() {
        pictures_on(&set.layers, &mut seen, &mut out);
    }
    for version in document.scene().versions() {
        for painting in &version.paint {
            let bare = painting.paint.pack(&[]);
            pictures_on(&bare.bare.layers, &mut seen, &mut out);
        }
    }
    out
}

/// Stored pictures, checked before they are unpacked: no bigger than a
/// decal's is kept, and unpacking to as many pixels as they say.
pub(crate) fn pictures_from(stored: Bounded<PictureV125>) -> Result<Pictures, Problem> {
    let damaged = || -> Problem { tr("a decal's picture in it is damaged").into() };
    if stored.len() > MOST {
        return Err(damaged());
    }
    let mut out = HashMap::new();
    for picture in stored {
        let picture = picture_from(&picture, damaged)?;
        out.insert(picture.key(), picture);
    }
    Ok(out)
}

/// One stored picture, checked before it is unpacked; `damaged` says which
/// it is.
pub(crate) fn picture_from(
    stored: &PictureV125,
    damaged: impl Fn() -> Problem,
) -> Result<Picture, Problem> {
    let (width, height) = (stored.width, stored.height);
    if width == 0 || height == 0 || width > MOST_ACROSS || height > MOST_ACROSS {
        return Err(damaged());
    }
    let bytes = width as usize * height as usize * 4;
    // (Its smaller copies are half as much again at most.)
    if !crate::limits::spend(bytes + bytes / 2) {
        return Err(tr(crate::limits::TOO_MUCH).into());
    }
    let rgba = zstd::bulk::decompress(&stored.packed.0, bytes).map_err(|_| damaged())?;
    Picture::new(width, height, rgba).ok_or_else(damaged)
}
