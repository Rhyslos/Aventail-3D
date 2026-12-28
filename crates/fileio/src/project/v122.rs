//! Version 122 of the project file ([decision 0349](../../../../docs/decisions/0349-better-brushes.md)):
//! version 121's, with what is new about a brush stroke's dabs kept with it
//! (`v65::StrokeV65::form`): how flat its tip was, which way it lay, how its
//! dabs varied and how rough it was, and which picture its tip was. The
//! pictures are kept once each, beside the scene
//! (`v43::ProjectV43::tips`), so strokes are painted again as they were
//! even where the person's own library hasn't them.
//!
//! An older app would paint such strokes again as plain ones, so the version
//! goes up. A preset file with such brushes has a format of its own for the
//! same reason ([`crate::preset`]).

use super::v1::Problem;
use super::v107::PackedBytes;
use crate::limits::Bounded;
use paint::{Form, Grain, StrokeRecord, Tip, Turns, Vary};
use scene::Document;
use sculpt::Alpha;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use words::tr;

/// How hard zstd works on a picture.
const PACK_LEVEL: i32 = 3;

/// The most pictures a file holds.
const MOST: usize = 2048;

/// A brush's form as files hold it. The same in projects, in preset files
/// and among the brushes the app keeps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BrushForm {
    /// How high its tip is beside its width.
    pub roundness: f32,
    /// How far it is turned, in degrees.
    pub angle: f32,
    /// Which way its top points, by number (`paint::Turns::index`).
    pub turns: u8,
    /// How its dabs vary (`paint::Vary::to_array`).
    pub vary: [f32; 7],
    /// How coarse it is, and how much of that shows.
    pub grain: [f32; 2],
    /// How its dabs grow from the stroke (version 124): none in files from
    /// before, and for a brush whose dabs don't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grow: Option<super::v124::BrushGrow>,
}

impl BrushForm {
    /// `form` as stored.
    pub fn of(form: &Form) -> Self {
        Self {
            roundness: form.roundness,
            angle: form.angle,
            turns: form.turns.index(),
            vary: form.vary.to_array(),
            grain: [form.grain.coarse, form.grain.much],
            grow: form.grow.as_ref().map(super::v124::BrushGrow::of),
        }
    }

    /// The form stored, or `None` for one with numbers out of range, or
    /// pointing a way this version doesn't know.
    pub fn form(&self) -> Option<Form> {
        let form = Form {
            roundness: self.roundness,
            angle: self.angle,
            turns: Turns::from_index(self.turns)?,
            vary: Vary::from_array(self.vary),
            grain: Grain {
                coarse: self.grain[0],
                much: self.grain[1],
            },
            grow: match self.grow {
                Some(grow) => Some(grow.grow()?),
                None => None,
            },
        };
        form.is_valid().then_some(form)
    }
}

/// What is new about a stroke's dabs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StrokeFormV122 {
    pub(crate) form: BrushForm,
    /// Its tip's picture, by its key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) picture: Option<u64>,
}

/// A brush tip's picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct TipV122 {
    pub(crate) name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// One byte a pixel, packed with zstd.
    pub(crate) packed: PackedBytes,
}

/// What to store of `stroke`: nothing for one with nothing new about it.
pub(crate) fn form_of(stroke: &StrokeRecord) -> Option<StrokeFormV122> {
    stroke.brush().has_form().then(|| StrokeFormV122 {
        form: BrushForm::of(&stroke.form),
        picture: stroke.picture.as_ref().map(|p| p.key()),
    })
}

/// The pictures of brush tips a file holds, by their keys.
#[derive(Debug, Clone, Default)]
pub(crate) struct Tips {
    tips: HashMap<u64, Arc<Alpha>>,
    /// And its decals' pictures (version 125).
    pub(crate) pictures: super::v125::Pictures,
}

impl Tips {
    /// The form and picture of a stroke with tip `tip`, checked: a picture
    /// the file hasn't, or one for a tip that isn't one, is damage.
    pub(crate) fn form(
        &self,
        stored: Option<StrokeFormV122>,
        tip: Tip,
    ) -> Result<(Form, Option<Arc<Alpha>>), Problem> {
        let damaged = || -> Problem { tr("its painted textures are damaged").into() };
        let Some(stored) = stored else {
            return Ok((Form::default(), None));
        };
        let form = stored.form.form().ok_or_else(damaged)?;
        let picture = match stored.picture {
            None => None,
            Some(_) if tip != Tip::Picture => return Err(damaged()),
            Some(key) => Some(Arc::clone(self.tips.get(&key).ok_or_else(damaged)?)),
        };
        Ok((form, picture))
    }

    /// The same with the decals' `pictures`, unpacked.
    pub(crate) fn with_pictures(
        self,
        pictures: Bounded<super::v125::PictureV125>,
    ) -> Result<Self, Problem> {
        Ok(Self {
            pictures: super::v125::pictures_from(pictures)?,
            ..self
        })
    }

    /// The pictures themselves.
    pub(crate) fn into_pictures(self) -> impl Iterator<Item = Arc<Alpha>> {
        self.tips.into_values()
    }
}

/// `picture` as stored.
pub(crate) fn tip_of(picture: &Alpha) -> TipV122 {
    TipV122 {
        name: picture.name().to_string(),
        width: picture.width(),
        height: picture.height(),
        packed: PackedBytes(zstd::bulk::compress(picture.values(), PACK_LEVEL).unwrap_or_default()),
    }
}

/// `pictures` as stored, each once.
pub(crate) fn tips_of<'a>(pictures: impl IntoIterator<Item = &'a Arc<Alpha>>) -> Bounded<TipV122> {
    let mut seen = std::collections::BTreeSet::new();
    pictures
        .into_iter()
        .filter(|p| seen.insert(p.key()))
        .map(|p| tip_of(p))
        .collect()
}

/// The pictures of every stroke of `document`, on its layers and in its
/// versions of the unwrap, as stored.
pub(crate) fn tips_in(document: &Document) -> Bounded<TipV122> {
    let mut strokes = super::v120::own_strokes(document);
    for version in document.scene().versions() {
        for painting in &version.paint {
            super::v120::strokes_on(&painting.paint.pack(&[]).bare.layers, &mut strokes);
        }
    }
    let pictures: Vec<Arc<Alpha>> = strokes.iter().filter_map(|s| s.picture.clone()).collect();
    tips_of(&pictures)
}

/// Stored pictures, checked before they are unpacked: no bigger than a
/// picture is kept, and unpacking to as many pixels as they say.
pub(crate) fn tips_from(stored: Bounded<TipV122>) -> Result<Tips, Problem> {
    let damaged = || -> Problem { tr("a brush tip's picture in it is damaged").into() };
    if stored.len() > MOST {
        return Err(damaged());
    }
    let mut tips = HashMap::new();
    for tip in stored {
        let most = sculpt::alpha::MAX_ALPHA_SIDE;
        if tip.width == 0 || tip.height == 0 || tip.width > most || tip.height > most {
            return Err(damaged());
        }
        let pixels = tip.width as usize * tip.height as usize;
        if !crate::limits::spend(pixels) {
            return Err(tr(crate::limits::TOO_MUCH).into());
        }
        let values = zstd::bulk::decompress(&tip.packed.0, pixels).map_err(|_| damaged())?;
        let picture =
            Alpha::new(tip.width, tip.height, values, &tip.name).map_err(|_| damaged())?;
        // (One made in code is that one again, so it is shared.)
        let made = sculpt::alpha::Made::ALL
            .into_iter()
            .map(sculpt::alpha::made)
            .find(|m| m.key() == picture.key());
        tips.insert(picture.key(), made.unwrap_or_else(|| Arc::new(picture)));
    }
    Ok(Tips {
        tips,
        pictures: HashMap::new(),
    })
}
