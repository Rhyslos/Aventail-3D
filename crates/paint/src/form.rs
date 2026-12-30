//! What a brush's dabs look like beyond the shape of their tip
//! ([decision 0349](../../../docs/decisions/0349-better-brushes.md)): how
//! flat they are and which way they lie, how they vary from one to the
//! next, and how rough chalk and a dry brush are.
//!
//! Every tip has a **top**. It points up the view, the way the stroke goes
//! or the way the pen leans ([`Turns`]), turned by an angle; roundness
//! lowers the tip towards a line across that way. So a flat brush that
//! follows the stroke paints as wide as it is, whichever way it is pulled.
//!
//! The variation of a dab is worked out from the stroke's own number and
//! the dab's, never kept: the same dabs come out when a
//! stroke is painted again.
//!
//! A brush whose [`Form`] is the standard one, with one of the five tips
//! from before, paints as it did before there were forms, to the texel.

use crate::brush::{Brush, BrushKind, edge};
use crate::grow::{Grow, Sprout};
use crate::tip::{Tip, TipDab, TipTexel, hash};
use crate::tip_picture::{Level, TipPicture};
use glam::{Mat2, Vec2};

/// Which way a tip's top points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Turns {
    /// The way the stroke goes: the standard.
    #[default]
    Stroke,
    /// Up the view (up the texture, in the UV Editor), however the stroke
    /// goes.
    Fixed,
    /// The way the pen leans; with a mouse or an upright pen, the way the
    /// stroke goes.
    Pen,
}

impl Turns {
    /// Every one, in the order saved files number them.
    pub const ALL: [Self; 3] = [Self::Stroke, Self::Fixed, Self::Pen];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0) as u8
    }

    /// The one saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

/// How far a pen leans before its way counts (0 upright, 1 flat).
const LEANS: f32 = 0.15;

/// How much a brush's dabs differ from one to the next: each from 0, not at
/// all.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vary {
    /// How much smaller some are, 0 to 1.
    pub size: f32,
    /// How far they turn, 0 to 1 of half a turn either way.
    pub angle: f32,
    /// How far they land from the stroke, as a share of the brush's width,
    /// 0 to [`Vary::MOST_PLACE`].
    pub place: f32,
    /// How much weaker some are, 0 to 1.
    pub strength: f32,
    /// How far their hue goes from the brush's, 0 to 1 of half the colour
    /// wheel either way.
    pub hue: f32,
    /// How much stronger or greyer their colours are, 0 to 1.
    pub saturation: f32,
    /// How much lighter or darker, 0 to 1.
    pub lightness: f32,
}

/// How one dab differs from the brush.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Varied {
    /// Its size and strength times these.
    pub(crate) size: f32,
    pub(crate) strength: f32,
    /// Turned by this, in radians, anticlockwise.
    pub(crate) turn: f32,
    /// Moved by this, in the brush's radii, in the dab's own frame.
    pub(crate) place: Vec2,
    /// Its hue, saturation and lightness changed by these, -1 to 1.
    pub(crate) colour: [f32; 3],
}

impl Varied {
    pub(crate) const NOT: Self = Self {
        size: 1.0,
        strength: 1.0,
        turn: 0.0,
        place: Vec2::ZERO,
        colour: [0.0; 3],
    };
}

/// The smallest a dab gets, of the brush's size.
const SMALLEST: f32 = 0.05;

impl Vary {
    /// How far dabs may land from the stroke, in the brush's widths.
    pub const MOST_PLACE: f32 = 2.0;

    /// Whether any dab differs from another.
    pub fn is_any(&self) -> bool {
        *self != Self::default()
    }

    /// Whether dabs have colours of their own.
    pub fn has_colours(&self) -> bool {
        self.hue > 0.0 || self.saturation > 0.0 || self.lightness > 0.0
    }

    /// Its seven numbers, in the order saved files hold them.
    pub fn to_array(&self) -> [f32; 7] {
        [
            self.size,
            self.angle,
            self.place,
            self.strength,
            self.hue,
            self.saturation,
            self.lightness,
        ]
    }

    /// The one with these numbers ([`Self::to_array`]).
    pub fn from_array(
        [size, angle, place, strength, hue, saturation, lightness]: [f32; 7],
    ) -> Self {
        Self {
            size,
            angle,
            place,
            strength,
            hue,
            saturation,
            lightness,
        }
    }

    /// The same, its numbers kept in range.
    pub fn clamped(&self) -> Self {
        let mut all = self.to_array();
        for (i, v) in all.iter_mut().enumerate() {
            let most = if i == 2 { Self::MOST_PLACE } else { 1.0 };
            *v = if v.is_finite() {
                v.clamp(0.0, most)
            } else {
                0.0
            };
        }
        Self::from_array(all)
    }

    /// How dab `dab` of stroke `stroke` differs, for a brush doing `kind`.
    pub(crate) fn of(&self, kind: BrushKind, stroke: u32, dab: u32) -> Varied {
        if !self.is_any() {
            return Varied::NOT;
        }
        let of = |n: u32| {
            hash(
                stroke.wrapping_mul(0xC2B2_AE3D) ^ dab.rotate_left(16),
                dab.wrapping_mul(16).wrapping_add(n),
            )
        };
        let either = |n: u32| of(n) * 2.0 - 1.0;
        let far = of(5).sqrt() * self.place * 2.0;
        // What a smudge carries goes with it in one piece, and the seam
        // blend brush stays on its seam.
        let stays = matches!(kind, BrushKind::Smudge | BrushKind::SeamBlend);
        Varied {
            size: if kind == BrushKind::Smudge {
                1.0
            } else {
                (1.0 - self.size * of(1)).max(SMALLEST)
            },
            strength: 1.0 - self.strength * of(2),
            turn: either(3) * self.angle * std::f32::consts::PI,
            place: if stays {
                Vec2::ZERO
            } else {
                Vec2::from_angle(of(4) * std::f32::consts::TAU) * far
            },
            colour: [
                either(6) * self.hue,
                either(7) * self.saturation,
                either(8) * self.lightness,
            ],
        }
    }
}

/// How rough a chalk or a dry brush is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grain {
    /// How coarse it is, beside the standard: [`Grain::COARSE`].
    pub coarse: f32,
    /// How much of it shows, 0 to 1; a half is the standard.
    pub much: f32,
}

impl Grain {
    /// The finest and the coarsest.
    pub const COARSE: (f32, f32) = (0.25, 4.0);
}

impl Default for Grain {
    fn default() -> Self {
        Self {
            coarse: 1.0,
            much: 0.5,
        }
    }
}

/// A brush's form: see the module's own words.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Form {
    /// How high the tip is beside its width: 1 as high as wide, down to
    /// [`Form::FLATTEST`].
    pub roundness: f32,
    /// How far it is turned from where it points, in degrees, -180 to 180,
    /// anticlockwise.
    pub angle: f32,
    /// Which way it points.
    pub turns: Turns,
    /// How its dabs vary.
    pub vary: Vary,
    /// How rough it is, for the tips that are.
    pub grain: Grain,
    /// How its dabs grow from the stroke ([decision 0351](../../../docs/decisions/0351-leaves-that-grow.md)),
    /// for a picture tip; `None` for dabs that lie on it with their middles.
    pub grow: Option<Grow>,
}

impl Default for Form {
    fn default() -> Self {
        Self {
            roundness: 1.0,
            angle: 0.0,
            turns: Turns::Stroke,
            vary: Vary::default(),
            grain: Grain::default(),
            grow: None,
        }
    }
}

impl Form {
    /// The flattest a tip gets.
    pub const FLATTEST: f32 = 0.05;

    /// The same, its numbers kept in range.
    pub fn clamped(&self) -> Self {
        let within = |v: f32, (low, high): (f32, f32), else_: f32| {
            if v.is_finite() {
                v.clamp(low, high)
            } else {
                else_
            }
        };
        Self {
            roundness: within(self.roundness, (Self::FLATTEST, 1.0), 1.0),
            angle: turned_to(self.angle),
            turns: self.turns,
            vary: self.vary.clamped(),
            grain: Grain {
                coarse: within(self.grain.coarse, Grain::COARSE, 1.0),
                much: within(self.grain.much, (0.0, 1.0), 0.5),
            },
            grow: self.grow.map(|g| g.clamped()),
        }
    }

    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        *self == self.clamped()
    }
}

/// `angle` in degrees, brought round to -180 to 180 (0 for one that isn't a
/// number).
pub fn turned_to(angle: f32) -> f32 {
    if !angle.is_finite() {
        0.0
    } else if (-180.0..=180.0).contains(&angle) {
        angle
    } else {
        (angle + 180.0).rem_euclid(360.0) - 180.0
    }
}

impl Brush {
    /// Whether its dabs look the same whichever way they lie.
    pub fn is_round(&self) -> bool {
        matches!(self.tip, Tip::Round | Tip::Chalk) && self.form.roundness >= 1.0
    }

    /// Whether there is anything of decision 0349 about it.
    pub fn has_form(&self) -> bool {
        // (Growing is a picture's, and nothing to any other tip.)
        let form = Form {
            grow: None,
            ..self.form
        };
        matches!(self.tip, Tip::Square | Tip::Picture) || form != Form::default()
    }

    /// Whether where its dabs' paint lands depends on which way they lie:
    /// it is then kept with the stroke.
    pub fn needs_a_way(&self) -> bool {
        self.tip.needs_a_way() || !self.is_round() || self.form.vary.place > 0.0
    }

    /// Whether its first dab waits until the stroke has gone far enough to
    /// have a way.
    pub fn waits_for_a_way(&self) -> bool {
        let plain_specks = self.tip == Tip::Spatter && self.form.roundness >= 1.0;
        self.turns() != Turns::Fixed && !self.is_round() && !plain_specks
    }

    /// Over how much of its radius the brush turns with its stroke: a flat
    /// one or a picture takes a while, or its corners leave notches as the
    /// mouse goes from pixel to pixel. Bristle and Dry brush turn at once,
    /// as they always did.
    pub fn turns_over(&self) -> f32 {
        let new = matches!(self.tip, Tip::Square | Tip::Picture) || self.form.roundness < 1.0;
        if self.waits_for_a_way() && new {
            0.5
        } else {
            0.0
        }
    }

    /// Whether how the pen leans changes its dabs.
    pub fn minds_the_lean(&self) -> bool {
        self.tip.follows_stroke() || (self.turns() == Turns::Pen && !self.is_round())
    }

    /// Whether its dabs are those of before decision 0349, for one turned by
    /// `turn` more than the brush.
    pub(crate) fn is_plain(&self, turn: f32) -> bool {
        let form = &self.form;
        let known = !matches!(self.tip, Tip::Square | Tip::Picture);
        let lies = self.is_round()
            || (form.roundness >= 1.0
                && form.angle == 0.0
                && form.turns == Turns::Stroke
                && turn == 0.0);
        let rough = matches!(self.tip, Tip::Chalk | Tip::DryBrush);
        known && lies && (!rough || form.grain == Grain::default())
    }

    /// How far its dabs' paint reaches, in its radii: a square's corners lie
    /// further out than its sides.
    pub(crate) fn spread(&self) -> f32 {
        match self.tip {
            Tip::Square | Tip::Picture => std::f32::consts::SQRT_2,
            _ => 1.0,
        }
    }
}

/// One dab's tip, ready to say how much of each texel it lays.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamp<'a> {
    brush: &'a Brush,
    dab: TipDab,
    /// From a place in the dab's frame to right and top in the tip; `None`
    /// for a dab of before decision 0349.
    into: Option<Mat2>,
    /// The tip's picture, how closely it is read, and how much of the brush
    /// it fills.
    picture: Option<(&'a TipPicture, Level)>,
}

/// How the pen leans in a tip whose top lies at `top` (its sine and cosine)
/// from the stroke's way.
fn leaning(lean: Vec2, (sin, cos): (f32, f32)) -> Vec2 {
    Vec2::new(lean.x * cos + lean.y * sin, -lean.x * sin + lean.y * cos)
}

/// Which way the top of `brush`'s tip lies in a dab, as an angle from the
/// way the dab lies (clockwise as seen, as angles on the screen go).
fn top_of(brush: &Brush, lean: Vec2, turn: f32) -> f32 {
    let from = match brush.turns() {
        Turns::Stroke => 0.0,
        // The way it lies is then across the view.
        Turns::Fixed => -std::f32::consts::FRAC_PI_2,
        Turns::Pen if lean.length() > LEANS => lean.to_angle(),
        Turns::Pen => 0.0,
    };
    from - brush.turned().to_radians() - turn
}

impl<'a> Stamp<'a> {
    /// `brush`'s tip as `dab` lies, turned by `turn` more than the brush
    /// (radians, anticlockwise), with its `picture`, on texels `texel`
    /// across (in the units of the dab's radius).
    pub(crate) fn new(
        brush: &'a Brush,
        dab: TipDab,
        turn: f32,
        picture: Option<&'a TipPicture>,
        texel: f32,
    ) -> Self {
        if brush.is_plain(turn) {
            return Self {
                brush,
                dab,
                into: None,
                picture: None,
            };
        }
        let (sin, cos) = dab.turn;
        let top = top_of(brush, dab.lean, turn).sin_cos();
        // Along the way it lies and across it, then right and top.
        let flip = if dab.flipped { -1.0 } else { 1.0 };
        let along = Vec2::new(cos, sin);
        let across = Vec2::new(-sin, cos) * flip;
        let up = along * top.1 + across * top.0;
        let right = across * top.1 - along * top.0;
        let into = Mat2::from_cols(Vec2::new(right.x, up.x), Vec2::new(right.y, up.y));
        let height = brush.form.roundness;
        let picture = picture
            .filter(|_| brush.tip == Tip::Picture)
            .map(|p| (p, p.level(texel / dab.radius.max(1e-9), height)));
        Self {
            brush,
            dab: TipDab {
                lean: leaning(dab.lean, top),
                flipped: false,
                ..dab
            },
            into: Some(into),
            picture,
        }
    }

    /// How much of `texel` it lays, 0 to 1. (`round` is worked out here.)
    pub(crate) fn lays(&self, texel: &TipTexel, grain: impl Fn() -> f32) -> f32 {
        let (brush, radius) = (self.brush, self.dab.radius);
        let Some(into) = self.into else {
            let round = brush.cover(texel.offset.length(), radius, texel.size);
            return brush
                .tip
                .lays(&self.dab, &TipTexel { round, ..*texel }, grain);
        };
        let place = into * texel.offset;
        let tip = brush.tip;
        match tip {
            Tip::Round | Tip::Square => self.outline(tip, place, texel.size),
            Tip::Picture => match self.picture {
                Some((picture, level)) => {
                    let high = radius * brush.form.roundness;
                    let within = sides(place, (radius, high), 1.0, texel.size);
                    if within <= 0.0 {
                        return 0.0;
                    }
                    let much = picture.read(place / Vec2::new(radius, high), level);
                    much * within * self.fading(place, texel.size)
                }
                // Without its picture (taken out of the library, say).
                None => self.outline(Tip::Round, place, texel.size),
            },
            _ => {
                let round = self.outline(Tip::Round, place, texel.size);
                // The hairs lie along its top.
                let placed = Vec2::new(place.y, place.x);
                let offset = Vec2::new(place.y / brush.form.roundness, place.x);
                let texel = TipTexel {
                    round,
                    offset,
                    ..*texel
                };
                let still = brush.form.turns == Turns::Fixed;
                tip.lays_placed(
                    &self.dab,
                    &texel,
                    (placed / radius, still),
                    brush.form.grain,
                    grain,
                )
            }
        }
    }

    /// Whether its picture surely lays nothing between the places `corners`
    /// (offsets from the dab's middle), nor within `beside` of there.
    pub(crate) fn is_blank(&self, corners: impl Iterator<Item = Vec2>, beside: f32) -> bool {
        let (Some(into), Some((picture, level))) = (self.into, self.picture) else {
            return false;
        };
        let size = Vec2::new(1.0, self.brush.form.roundness) * self.dab.radius;
        let (mut lo, mut hi) = (Vec2::INFINITY, Vec2::NEG_INFINITY);
        for corner in corners {
            let place = into * corner;
            (lo, hi) = (lo.min(place), hi.max(place));
        }
        picture.is_blank(((lo - beside) / size, (hi + beside) / size), level)
    }

    /// How much of a texel at `place` a whole round or square dab covers.
    fn outline(&self, tip: Tip, place: Vec2, size: f32) -> f32 {
        let radius = self.dab.radius;
        let flat = self.brush.form.roundness;
        let hard = self.brush.hardness.clamp(0.0, 1.0);
        if tip == Tip::Square {
            return sides(place, (radius, radius * flat), hard, size);
        }
        let (far, steep) = oval(place, flat);
        // One thinner than a texel lays less.
        let thin = (2.0 * radius * flat / size.max(1e-9)).min(1.0);
        edge(far, hard * radius, radius, size * steep).min(thin)
    }

    /// How a picture fades towards the brush's rim: not at all with full
    /// hardness, from the middle on with none.
    fn fading(&self, place: Vec2, size: f32) -> f32 {
        let hard = self.brush.hardness.clamp(0.0, 1.0);
        if hard >= 1.0 {
            return 1.0;
        }
        let (far, steep) = oval(place, self.brush.form.roundness);
        let radius = self.dab.radius * (1.0 + (std::f32::consts::SQRT_2 - 1.0) * hard);
        edge(far, hard * radius, radius, size * steep)
    }
}

/// How far `place` lies from the middle of an oval `flat` times as high as
/// wide, measured across it, and how much faster that grows there than the
/// way itself.
fn oval(place: Vec2, flat: f32) -> (f32, f32) {
    let q = Vec2::new(place.x, place.y / flat);
    let far = q.length();
    if far <= 1e-9 {
        return (0.0, 1.0);
    }
    (far, Vec2::new(q.x, q.y / flat).length() / far)
}

/// How much of a texel at `place` a box `wide` and `high` (from its middle
/// to its sides) covers, at full strength in its `hard` part.
fn sides(place: Vec2, (wide, high): (f32, f32), hard: f32, size: f32) -> f32 {
    let across = edge(place.x.abs(), hard * wide, wide, size);
    if across <= 0.0 {
        return 0.0;
    }
    across * edge(place.y.abs(), hard * high, high, size)
}

/// How far outside a dab's edge a place lies, for drawing the edge: `place`
/// in the dab's frame in its radii, less than 0 inside.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rim<'a> {
    /// From the frame to right and top in the tip.
    into: Mat2,
    kind: RimKind<'a>,
    flat: f32,
}

#[derive(Debug, Clone, Copy)]
enum RimKind<'a> {
    Oval,
    Box,
    Picture(&'a TipPicture),
}

impl<'a> Rim<'a> {
    /// The rim of `brush`'s dabs lying as `dab` does, turned by `turn` more
    /// than the brush, `None` for a circle.
    pub(crate) fn of(
        brush: &'a Brush,
        (dab, turn): (&TipDab, f32),
        picture: Option<&'a TipPicture>,
    ) -> Option<Self> {
        if brush.form.roundness >= 1.0 && !matches!(brush.tip, Tip::Square | Tip::Picture) {
            return None;
        }
        let kind = match (brush.tip, picture) {
            (Tip::Square, _) => RimKind::Box,
            (Tip::Picture, Some(picture)) => RimKind::Picture(picture),
            _ => RimKind::Oval,
        };
        if matches!(kind, RimKind::Oval) && brush.form.roundness >= 1.0 {
            return None;
        }
        // (The plain ones are ruled out above; Stamp works out how it lies.)
        let turned = Brush {
            tip: Tip::Square,
            form: Form {
                turns: brush.turns(),
                angle: brush.turned(),
                ..brush.form
            },
            ..*brush
        };
        Some(Self {
            into: Stamp::new(&turned, *dab, turn, None, 1.0).into?,
            kind,
            flat: brush.form.roundness,
        })
    }

    /// See [`Rim`]; `level` 1 for the edge itself, less for where the hard
    /// part ends.
    pub(crate) fn outside(&self, place: Vec2, level: f32) -> f32 {
        let p = self.into * place;
        match self.kind {
            RimKind::Oval => {
                let (far, steep) = oval(p, self.flat);
                (far - level) / steep
            }
            RimKind::Box => (p.x.abs() - level).max(p.y.abs() - level * self.flat),
            RimKind::Picture(picture) => {
                let q = Vec2::new(p.x, p.y / self.flat);
                (picture.outside(q) + (1.0 - level)).min(2.0)
            }
        }
    }
}

/// `brush`'s outline as places round its middle, in its radii, across and
/// down, for a dab lying `angle` (radians) on a flat view: one loop, or one
/// for each side a brush that grows from the stroke lays dabs on, round the
/// middle of the stroke. `None` for a circle.
pub fn flat_outline(
    brush: &Brush,
    angle: f32,
    picture: Option<&TipPicture>,
) -> Option<Vec<Vec<Vec2>>> {
    let Some(grow) = brush.growing() else {
        return Some(vec![outline_of(brush, (angle, Sprout::None), picture)?]);
    };
    let brush = brush.like_itself().with_foot(picture);
    let sides = grow.sides().iter();
    sides
        .map(|side| outline_of(&brush, (angle, *side), picture))
        .collect()
}

/// The loop of one dab that does `sprout`.
fn outline_of(
    brush: &Brush,
    (angle, sprout): (f32, Sprout),
    picture: Option<&TipPicture>,
) -> Option<Vec<Vec2>> {
    let by = brush.varied(0, sprout);
    let middle = match sprout {
        Sprout::None => Vec2::ZERO,
        _ => Vec2::from_angle(angle).rotate(by.place),
    };
    let turn = if sprout == Sprout::None { 0.0 } else { by.turn };
    let dab = TipDab {
        radius: 1.0,
        turn: angle.sin_cos(),
        seed: 0,
        stroke: 0,
        lean: Vec2::ZERO,
        gone: 0.0,
        flipped: false,
    };
    let rim = Rim::of(brush, (&dab, turn), picture)?;
    const ROUND: usize = 96;
    let out = (0..=ROUND)
        .map(|i| {
            let way = Vec2::from_angle(std::f32::consts::TAU * (i % ROUND) as f32 / ROUND as f32);
            // The rim goes round its middle once: halve towards it.
            let (mut near, mut far) = (0.0f32, 1.5f32);
            for _ in 0..18 {
                let half = (near + far) * 0.5;
                if rim.outside(way * half, 1.0) < 0.0 {
                    near = half;
                } else {
                    far = half;
                }
            }
            middle + way * near
        })
        .collect();
    Some(out)
}

/// `color` as a dab varied by `by` (hue, saturation, lightness, -1 to 1)
/// lays it.
pub(crate) fn tinted(color: [u8; 4], by: [f32; 3]) -> [f32; 4] {
    let [r, g, b, a] = color.map(f32::from);
    if by == [0.0; 3] {
        return [r, g, b, a];
    }
    let change = crate::ColourChange {
        hue: by[0] * 180.0,
        saturation: by[1],
        lightness: by[2],
        ..crate::ColourChange::default()
    };
    let [r, g, b] = change
        .changed([r / 255.0, g / 255.0, b / 255.0])
        .map(|v| (v * 255.0).clamp(0.0, 255.0));
    [r, g, b, a]
}

#[cfg(test)]
mod tests;
