//! The brush: its settings and how its strength falls off from its middle.

/// Smallest and largest brush radius, in screen points.
pub const RADIUS_RANGE: std::ops::RangeInclusive<f32> = 0.5..=1000.0;

/// What the brush does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum BrushKind {
    /// Lays its colour on.
    #[default]
    Paint,
    /// Takes paint away.
    Erase,
    /// Drags the paint under it along the stroke (decision 0186).
    Smudge,
    /// Mixes the colours under it together, softly.
    Blend,
    /// Softens what is under it a little each pass.
    Blur,
    /// Turns the hue of what is under it round the colour wheel.
    HueShift,
    /// Paints a picture laid over the view (a stencil) onto the surface.
    Projection,
    /// Copies paint from another place (set with V + click).
    Clone,
    /// Evens out the two sides of a UV seam where it is stroked along it;
    /// does nothing away from seams ([decision 0294](../../../docs/decisions/0294-seam-blend-brush.md)).
    SeamBlend,
}

impl BrushKind {
    /// Every kind, in the order saved files number them.
    pub const ALL: [BrushKind; 9] = [
        Self::Paint,
        Self::Erase,
        Self::Smudge,
        Self::Blend,
        Self::Blur,
        Self::HueShift,
        Self::Projection,
        Self::Clone,
        Self::SeamBlend,
    ];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0) as u8
    }

    /// The kind saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    /// Whether it changes what is already painted rather than laying on
    /// a colour (smudge, blend, blur, hue shift, clone, seam blend).
    pub fn is_effect(self) -> bool {
        matches!(
            self,
            Self::Smudge
                | Self::Blend
                | Self::Blur
                | Self::HueShift
                | Self::Clone
                | Self::SeamBlend
        )
    }
}

/// How a dab's shape is laid on the surface ([decision 0217](../../../docs/decisions/0217-alignment-and-size-space.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Alignment {
    /// Seen from the camera: the dab is round on screen and stretches
    /// where the surface turns away. The first way the brush worked.
    Camera,
    /// Laid on the surface and wrapped round it: the dab keeps its size
    /// measured along the surface, however the surface turns or is seen.
    /// The standard ([decision 0333](../../../docs/decisions/0333-even-strokes.md)).
    #[default]
    Wrap,
    /// Laid flat on the surface where it lands: round on the surface,
    /// fading out where the surface curves away from that flat.
    Planar,
    /// Laid on the texture: round in the UV layout, so it follows how the
    /// UVs are stretched and stops at a seam.
    Uv,
}

impl Alignment {
    /// Every way, in the order saved files number them.
    pub const ALL: [Alignment; 4] = [Self::Camera, Self::Wrap, Self::Planar, Self::Uv];

    /// Every way, in the order the Paint tab shows them: the standard
    /// first.
    pub const SHOWN: [Alignment; 4] = [Self::Wrap, Self::Planar, Self::Camera, Self::Uv];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|a| *a == self).unwrap_or(0) as u8
    }

    /// The way saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

/// Which way of working out where paint lands a stroke was painted with:
/// kept with each stroke, so an old one painted again (at another texture
/// size) comes out as it was painted ([decision 0333](../../../docs/decisions/0333-even-strokes.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Laying {
    /// Distances straight through space, fading on surfaces turned far
    /// away: strokes from before December 2026.
    Straight,
    /// Distances along the surface, at full strength wherever it can be
    /// seen; tips follow the stroke on the surface (decision 0333).
    Along,
    /// The same, with edges smoothed to the texel, grain that belongs to
    /// the shape, bristles of the stroke's own, and weak paint that gets
    /// to its colour ([decision 0337](../../../docs/decisions/0337-strokes-follow-the-hand.md)).
    #[default]
    Fine,
}

impl Laying {
    /// Whether distances are measured along the surface.
    pub fn is_along(self) -> bool {
        self != Self::Straight
    }

    /// Whether it lands as decision 0337 has it.
    pub fn is_fine(self) -> bool {
        self == Self::Fine
    }
}

/// A brush's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brush {
    /// Paint or erase.
    pub kind: BrushKind,
    /// Its radius on screen, in points.
    pub radius: f32,
    /// How much of its radius is at full strength, 0 to 1 (1: a hard
    /// edge; 0: fading from the middle).
    pub hardness: f32,
    /// How much one stroke lays on at most, 0 to 1. Within a stroke,
    /// paint doesn't pile up where dabs overlap.
    pub flow: f32,
    /// The gap between dabs, as a share of the brush's width.
    pub spacing: f32,
    /// Its colour (sRGB, with alpha).
    pub color: [u8; 4],
    /// Whether it paints parts hidden from the camera too.
    pub through: bool,
    /// The shape of its dabs (decision 0185).
    pub tip: crate::tip::Tip,
    /// How far the hue shift turns the hue, -0.5 to 0.5 of the way round
    /// (decision 0186).
    pub hue_shift: f32,
    /// How its dabs are laid on the surface (decision 0217).
    pub alignment: Alignment,
    /// How wide the grain is that chalk catches on, in the
    /// shape's own units ([`crate::grain::width`], fixed for a stroke as
    /// it begins).
    pub grain: f32,
    /// The stroke's own number: its bristles, how it rounds colours and how
    /// its dabs vary.
    pub seed: u32,
    /// How flat its tip is, which way it lies and how its dabs vary
    /// ([decision 0349](../../../docs/decisions/0349-better-brushes.md)).
    pub form: crate::Form,
    /// Where its tip's picture is held by, for dabs that grow from the
    /// stroke (its picture's: [`crate::TipPicture::foot`]).
    pub foot: crate::Foot,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            kind: BrushKind::Paint,
            radius: 20.0,
            hardness: 0.8,
            flow: 1.0,
            spacing: 0.1,
            color: [200, 120, 60, 255],
            through: false,
            tip: crate::tip::Tip::Round,
            hue_shift: 0.08,
            alignment: Alignment::default(),
            grain: 1.0,
            seed: 0,
            form: crate::Form::default(),
            foot: crate::Foot::default(),
        }
    }
}

/// How much of a texel lies within an edge falling from full, `hard` from
/// the middle, to none at `radius`, the texel being `distance` from the
/// middle and `texel` across (in the same units). The edge is never
/// narrower than a texel, so a hard one shows no steps, and a brush thinner
/// than a texel lays less rather than missing some.
pub(crate) fn edge(distance: f32, hard: f32, radius: f32, texel: f32) -> f32 {
    if radius <= 0.0 || distance >= radius + texel * 0.5 {
        return 0.0;
    }
    let ramp = radius - hard;
    let texel = texel.max(1e-9);
    let middle = (hard + radius) * 0.5;
    let x = ((middle - distance) / ramp.max(texel) + 0.5).clamp(0.0, 1.0);
    let smooth = x * x * (3.0 - 2.0 * x);
    // A narrow edge falls evenly, as a texel's covered part does.
    let wide = (ramp / texel - 1.0).clamp(0.0, 1.0);
    (x + (smooth - x) * wide).min(2.0 * middle / texel)
}

impl Brush {
    /// The strength at `distance` from the middle, for a brush of
    /// `radius`: 1 inside its hard part, falling smoothly to 0 at its edge.
    pub fn falloff(&self, distance: f32, radius: f32) -> f32 {
        if radius <= 0.0 || distance >= radius {
            return 0.0;
        }
        let hard = self.hardness.clamp(0.0, 1.0) * radius;
        if distance <= hard {
            return 1.0;
        }
        let t = (distance - hard) / (radius - hard).max(1e-6);
        let s = 1.0 - t;
        s * s * (3.0 - 2.0 * s)
    }

    /// The strength at `distance` from the middle of a brush of `radius`,
    /// smoothed over a texel `texel` across ([`Self::falloff`] is what
    /// strokes from before decision 0337 have).
    pub fn cover(&self, distance: f32, radius: f32, texel: f32) -> f32 {
        edge(
            distance,
            self.hardness.clamp(0.0, 1.0) * radius,
            radius,
            texel,
        )
    }

    /// Whether it paints texels hidden from the camera or facing away:
    /// when painting through, and always for the seam blend brush, whose
    /// two sides of a seam (one often turned away, round a corner) must
    /// move together; it changes only texels near seams near the dab
    /// ([decision 0294](../../../docs/decisions/0294-seam-blend-brush.md)).
    pub fn paints_through(&self) -> bool {
        self.through || self.kind == BrushKind::SeamBlend
    }

    /// The distance between dabs, in points.
    pub fn step(&self) -> f32 {
        let spacing = match self.kind {
            // Any further apart, what it drags along shows as ripples.
            BrushKind::Smudge => self.spacing.clamp(0.01, 0.04),
            _ => self.spacing.clamp(0.01, 4.0),
        };
        (spacing * self.radius * 2.0).max(0.5)
    }

    /// The same brush with its numbers kept in range.
    pub fn clamped(self) -> Self {
        Self {
            radius: self
                .radius
                .clamp(*RADIUS_RANGE.start(), *RADIUS_RANGE.end()),
            hardness: self.hardness.clamp(0.0, 1.0),
            flow: self.flow.clamp(0.0, 1.0),
            spacing: self.spacing.clamp(0.01, 4.0),
            hue_shift: if self.hue_shift.is_finite() {
                self.hue_shift.clamp(-0.5, 0.5)
            } else {
                0.0
            },
            form: self.form.clamped(),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falloff_is_full_inside_and_none_outside() {
        let brush = Brush {
            hardness: 0.5,
            ..Brush::default()
        };
        assert_eq!(brush.falloff(0.0, 10.0), 1.0);
        assert_eq!(brush.falloff(5.0, 10.0), 1.0);
        assert_eq!(brush.falloff(10.0, 10.0), 0.0);
        let mid = brush.falloff(7.5, 10.0);
        assert!(mid > 0.3 && mid < 0.7, "{mid}");
        assert_eq!(brush.falloff(1.0, 0.0), 0.0);
    }

    #[test]
    fn a_hard_brush_has_an_edge() {
        let brush = Brush {
            hardness: 1.0,
            ..Brush::default()
        };
        assert_eq!(brush.falloff(9.99, 10.0), 1.0);
    }

    #[test]
    fn an_edge_is_smoothed_over_a_texel() {
        let hard = Brush {
            hardness: 1.0,
            ..Brush::default()
        };
        // Half way down where the brush ends, over one texel.
        assert_eq!(hard.cover(9.4, 10.0, 1.0), 1.0);
        assert!((hard.cover(10.0, 10.0, 1.0) - 0.5).abs() < 1e-4);
        assert_eq!(hard.cover(10.6, 10.0, 1.0), 0.0);
        // Thinner than a texel: as much paint as fits, however it lies.
        for radius in [0.05f32, 0.1, 0.25, 0.4, 0.5, 0.7] {
            for shift in [0.0f32, 0.2, 0.5] {
                let across: f32 = (-4..=4)
                    .map(|i| hard.cover((i as f32 + shift).abs(), radius, 1.0))
                    .sum();
                assert!(
                    (across - radius * 2.0).abs() < 0.12,
                    "{radius} {shift}: {across}"
                );
            }
        }
        // A soft edge many texels wide is as it always was.
        let soft = Brush {
            hardness: 0.3,
            ..Brush::default()
        };
        for i in 0..40 {
            let d = i as f32 * 0.5;
            assert!((soft.cover(d, 20.0, 1.0) - soft.falloff(d, 20.0)).abs() < 1e-5);
        }
        assert_eq!(hard.cover(1.0, 0.0, 1.0), 0.0);
        assert!(hard.cover(0.0, 5.0, 0.0) >= 1.0);
    }

    #[test]
    fn alignments_keep_their_numbers() {
        for (i, a) in Alignment::ALL.into_iter().enumerate() {
            assert_eq!(a.index() as usize, i);
            assert_eq!(Alignment::from_index(a.index()), Some(a));
        }
        assert_eq!(Alignment::from_index(4), None);
        // Wrap is the standard, for the brush too (decision 0333).
        assert_eq!(Alignment::default(), Alignment::Wrap);
        assert_eq!(Brush::default().alignment, Alignment::Wrap);
        assert!(Alignment::ALL.iter().all(|a| Alignment::SHOWN.contains(a)));
    }

    #[test]
    fn numbers_are_kept_in_range() {
        let wild = Brush {
            radius: -3.0,
            hardness: 4.0,
            flow: -1.0,
            spacing: 0.0,
            ..Brush::default()
        }
        .clamped();
        assert_eq!(wild.radius, 0.5);
        assert_eq!(wild.hardness, 1.0);
        assert_eq!(wild.flow, 0.0);
        assert!(wild.step() >= 0.5);
    }
}
