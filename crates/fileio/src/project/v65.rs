//! Version 65 of the project file ([decision 0179](../../../../docs/decisions/0179-the-round-brush.md)):
//! version 64's, with the strokes painted on each paint layer
//! (`v64::LayerV64::strokes`, stored as [`StrokeV65`]): the brush and each
//! dab's place, facing and size on the shape, kept so a later version can
//! paint them again at another texture size or on a changed shape. Files
//! before version 65 hold none.

use super::v1::Problem;
use super::v122::Tips;
use crate::limits::Bounded;
use paint::{BrushKind, DabRecord, FillBy, FillRecord, StrokeRecord};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use words::tr;

/// A stroke as stored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StrokeV65 {
    /// 0 paint, 1 erase; from version 71 also 2 smudge, 3 blend, 4 blur,
    /// 5 hue shift, 6 projection, 7 clone.
    pub(crate) kind: u8,
    /// Its colour.
    pub(crate) color: [u8; 4],
    /// Its hardness.
    pub(crate) hardness: f32,
    /// Its flow.
    pub(crate) flow: f32,
    /// Whether it painted hidden parts too.
    pub(crate) through: bool,
    /// Its dabs: place (3), way towards the camera (3) and radius, seven
    /// numbers each.
    pub(crate) dabs: Bounded<[f32; 7]>,
    /// What the polygon fill tool filled (version 67): the polygon's id
    /// and 0 polygon, 1 UV piece, 2 material.
    #[serde(default = "Bounded::new")]
    pub(crate) fills: Bounded<(u32, u8)>,
    /// Each dab's strength, 0 to 1 (version 69): none when every dab had
    /// full strength (and in files before version 69).
    #[serde(default = "Bounded::new")]
    pub(crate) strengths: Bounded<f32>,
    /// The brush's tip (version 70): 0 round, 1 chalk, 2 bristle, 3 dry
    /// brush, 4 spatter.
    #[serde(default)]
    pub(crate) tip: u8,
    /// How its dabs were laid on the surface (version 83, decision 0217):
    /// 0 camera (and in files before version 83), 1 wrapped, 2 planar,
    /// 3 UV.
    #[serde(default)]
    pub(crate) alignment: u8,
    /// Which way of working out where its paint lands (version 117): 0
    /// straight through space (and in files before version 117), 1 along
    /// the surface.
    #[serde(default)]
    pub(crate) laying: u8,
    /// Which way it went at each dab (version 117): none when it isn't
    /// known or its tip looks the same whichever way.
    #[serde(default = "Bounded::new")]
    pub(crate) ways: Bounded<super::v117::WayV117>,
    /// What a stroke laid with its edges smoothed goes by (version 118):
    /// none for one laid as before.
    #[serde(default)]
    pub(crate) fine: Option<super::v118::FineV118>,
    /// Whether its layer's see-through part was locked (version 119).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) locked: bool,
    /// How its dabs were shaped, lay and varied (version 122): none for the
    /// ones from before, and for strokes with nothing of that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) form: Option<super::v122::StrokeFormV122>,
    /// The clean shapes it laid (version 123): none in files from before.
    #[serde(default = "Bounded::new", skip_serializing_if = "Bounded::is_empty")]
    pub(crate) figures: Bounded<super::v123::FigureV123>,
    /// How each dab grew from the stroke, by number (version 124): none for
    /// a stroke whose dabs didn't, and in files from before.
    #[serde(default = "Bounded::new", skip_serializing_if = "Bounded::is_empty")]
    pub(crate) sprouts: Bounded<u8>,
    /// Whether it was painted on a texture that tiles (version 127).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) repeats: bool,
}

/// The strokes to store for a layer.
pub(crate) fn strokes_of(strokes: &[Arc<StrokeRecord>]) -> Bounded<StrokeV65> {
    strokes
        .iter()
        .map(|s| StrokeV65 {
            kind: s.kind.index(),
            color: s.color,
            hardness: s.hardness,
            flow: s.flow,
            through: s.through,
            dabs: s
                .dabs
                .iter()
                .map(|d| {
                    [
                        d.at.x, d.at.y, d.at.z, d.toward.x, d.toward.y, d.toward.z, d.radius,
                    ]
                })
                .collect(),
            fills: s
                .fills
                .iter()
                .map(|f| (f.face, fill_by_index(f.by)))
                .collect(),
            tip: s.tip.index(),
            alignment: s.alignment.index(),
            laying: super::v117::laying_index(s.laying),
            ways: super::v117::ways_of(s),
            fine: super::v118::FineV118::of(s),
            locked: s.locked,
            repeats: s.repeats,
            form: super::v122::form_of(s),
            figures: super::v123::figures_of(s),
            sprouts: super::v124::sprouts_of(s),
            strengths: if s.dabs.iter().all(|d| d.strength == 1.0) {
                Bounded::new()
            } else {
                s.dabs.iter().map(|d| d.strength).collect()
            },
        })
        .collect()
}

fn fill_by_index(by: FillBy) -> u8 {
    match by {
        FillBy::Polygon => 0,
        FillBy::Piece => 1,
        FillBy::Material => 2,
    }
}

/// The stored strokes, checked: an unknown kind is refused (made by a
/// newer version), numbers out of range are damage. `tips` are the pictures
/// their tips name.
pub(crate) fn strokes_from(
    stored: Bounded<StrokeV65>,
    tips: &Tips,
) -> Result<Vec<Arc<StrokeRecord>>, Problem> {
    let mut out = Vec::new();
    for s in stored {
        let kind = BrushKind::from_index(s.kind).ok_or_else(|| -> Problem {
            tr(
                "it has a brush stroke of a kind this version doesn't know (made by a newer \
                version?)",
            )
            .into()
        })?;
        let fine = s.fine.unwrap_or_default();
        if [
            s.strengths.len(),
            s.ways.len(),
            fine.leans.len(),
            s.sprouts.len(),
        ]
        .iter()
        .any(|n| *n != 0 && *n != s.dabs.len())
        {
            return Err(tr("its painted textures are damaged").into());
        }
        let sprouts = super::v124::sprouts_from(&s.sprouts)?;
        let strength = |i: usize| s.strengths.get(i).copied().unwrap_or(1.0);
        let way = |i: usize| {
            let way = s.ways.get(i);
            way.map_or((glam::Vec3::ZERO, false), |w| (w.0.into(), w.1))
        };
        let tip = paint::Tip::from_index(s.tip).ok_or_else(|| -> Problem {
            tr(
                "it has a brush stroke with a tip this version doesn't know (made by a newer \
                version?)",
            )
            .into()
        })?;
        let (form, picture) = tips.form(s.form, tip)?;
        let alignment = paint::Alignment::from_index(s.alignment).ok_or_else(|| -> Problem {
            tr(
                "it has a brush stroke laid on the surface in a way this version doesn't know \
                (made by a newer version?)",
            )
            .into()
        })?;
        let laying = super::v117::laying_from(s.laying).ok_or_else(|| -> Problem {
            tr(
                "it has a brush stroke laid on the surface in a way this version doesn't know \
                (made by a newer version?)",
            )
            .into()
        })?;
        let record = StrokeRecord {
            tip,
            alignment,
            laying,
            grain: fine.grain,
            seed: fine.seed,
            form,
            picture,
            figures: super::v123::figures_from(s.figures)?,
            locked: s.locked,
            repeats: s.repeats,
            kind,
            color: s.color,
            hardness: s.hardness,
            flow: s.flow,
            through: s.through,
            dabs: s
                .dabs
                .iter()
                .enumerate()
                .map(|(i, d)| DabRecord {
                    at: glam::Vec3::new(d[0], d[1], d[2]),
                    toward: glam::Vec3::new(d[3], d[4], d[5]),
                    radius: d[6],
                    strength: strength(i),
                    way: way(i).0,
                    mirrored: way(i).1,
                    lean: fine.leans.get(i).map_or(glam::Vec2::ZERO, |l| (*l).into()),
                    sprout: sprouts.get(i).copied().unwrap_or_default(),
                })
                .collect(),
            fills: s
                .fills
                .into_iter()
                .map(|(face, by)| {
                    let by = match by {
                        0 => FillBy::Polygon,
                        1 => FillBy::Piece,
                        2 => FillBy::Material,
                        _ => return None,
                    };
                    Some(FillRecord { face, by })
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(|| -> Problem {
                    tr(
                        "it has a polygon fill of a kind this version doesn't know (made by a \
                        newer version?)",
                    )
                    .into()
                })?,
        };
        if !record.is_valid() {
            return Err(tr("its painted textures are damaged").into());
        }
        out.push(Arc::new(record));
    }
    Ok(out)
}
