//! Brush tips ([decision 0185](../../../docs/decisions/0185-brush-bar-and-tips.md)):
//! the shape a dab paints, for the stylised brush set. A tip gives each
//! texel a weight from where it lies in the dab (turned to follow the
//! stroke) and from the texel itself (so grain stays put on the texture,
//! like paper under chalk).

use glam::Vec2;

/// The shape of a brush's dabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tip {
    /// A round dab: full inside its hard part, fading to its edge.
    #[default]
    Round,
    /// A round dab broken by grain that stays on the texture: chalk or a
    /// pencil on rough paper.
    Chalk,
    /// Separate bristle lines along the stroke.
    Bristle,
    /// Bristles that skip, leaving gaps: a dry brush dragged over a
    /// surface.
    DryBrush,
    /// A scatter of small specks inside the dab.
    Spatter,
}

impl Tip {
    /// Whether its dabs look different depending on which way the stroke
    /// goes.
    pub fn needs_a_way(self) -> bool {
        matches!(self, Self::Bristle | Self::DryBrush | Self::Spatter)
    }

    /// Every tip, in the order the brush bar shows them.
    pub const ALL: [Tip; 5] = [
        Self::Round,
        Self::Chalk,
        Self::Bristle,
        Self::DryBrush,
        Self::Spatter,
    ];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0) as u8
    }

    /// The tip saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(index as usize).copied()
    }

    /// Whether the dab turns to follow the stroke.
    pub fn follows_stroke(self) -> bool {
        matches!(self, Self::Bristle | Self::DryBrush)
    }

    /// The weight, 0 to 1, of a texel at `offset` from the dab's middle
    /// (in the same units as `radius`), for a dab turned to `angle`
    /// (radians, along the stroke), numbered `seed` in its stroke, at
    /// texel `texel` of the texture. `round` is the plain round falloff
    /// at that distance (the brush's hardness).
    pub fn weight(
        self,
        offset: Vec2,
        radius: f32,
        angle: f32,
        seed: u32,
        texel: (u32, u32),
        round: f32,
    ) -> f32 {
        if round <= 0.0 || radius <= 0.0 {
            return 0.0;
        }
        match self {
            Self::Round => round,
            Self::Chalk => {
                // Grain fixed to the texture: rough paper.
                let grain = grain(texel.0, texel.1);
                // Solid in the middle, breaking up toward the edge.
                if grain < 0.75 * (1.0 - round) {
                    0.0
                } else {
                    round.max(0.35)
                }
            }
            Self::Bristle | Self::DryBrush => {
                let (sin, cos) = angle.sin_cos();
                // Across the stroke, -1 to 1.
                let across = (-offset.x * sin + offset.y * cos) / radius;
                let bristles = 9.0;
                let place = (across * 0.5 + 0.5) * bristles;
                let which = place.floor() as i32;
                let within = place - place.floor();
                // Each bristle a soft line, with its own strength.
                let line = 1.0 - ((within - 0.5).abs() * 2.0).powi(2);
                let strength = 0.55 + 0.45 * hash(which as u32, 17);
                let mut w = round * line.max(0.0) * strength;
                if self == Self::DryBrush {
                    // Bristles skip where the surface's grain is high.
                    let skip = grain(texel.0, texel.1) * 0.7 + hash(which as u32, seed / 3) * 0.3;
                    if skip > 0.55 {
                        w = 0.0;
                    }
                }
                w
            }
            Self::Spatter => {
                let mut most: f32 = 0.0;
                for i in 0..10u32 {
                    let a = hash(seed, i * 2) * std::f32::consts::TAU;
                    let r = hash(seed, i * 2 + 1).sqrt() * radius * 0.85;
                    let speck = radius * (0.08 + 0.1 * hash(seed ^ 0x55, i));
                    let at = Vec2::new(a.cos(), a.sin()) * r;
                    let d = offset.distance(at);
                    if d < speck {
                        most = most.max(1.0 - (d / speck).powi(4));
                    }
                }
                most
            }
        }
    }
}

/// A sample stroke of `tip` with `hardness`, `width` × `height` pixels:
/// an S-curve across, in grey on transparent (RGBA, row 0 at the top),
/// for the brush bar's cards.
pub fn preview(tip: Tip, hardness: f32, width: u32, height: u32) -> Vec<u8> {
    let mut alpha = vec![0.0f32; (width * height) as usize];
    let (w, h) = (width as f32, height as f32);
    let radius = (h * 0.28).max(1.0);
    let point = |t: f32| {
        Vec2::new(
            radius + t * (w - 2.0 * radius),
            h * 0.5 - (t * std::f32::consts::TAU).sin() * h * 0.18,
        )
    };
    let brush = crate::Brush {
        hardness,
        ..crate::Brush::default()
    };
    let steps = ((w / (radius * 0.25)).ceil() as u32).clamp(4, 400);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let at = point(t);
        let ahead = point((t + 0.01).min(1.0)) - point((t - 0.01).max(0.0));
        let angle = ahead.y.atan2(ahead.x);
        let (x0, x1) = (
            (at.x - radius).floor().max(0.0) as u32,
            (at.x + radius).ceil().min(w - 1.0) as u32,
        );
        let (y0, y1) = (
            (at.y - radius).floor().max(0.0) as u32,
            (at.y + radius).ceil().min(h - 1.0) as u32,
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                let offset = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at;
                let round = brush.falloff(offset.length(), radius);
                let weight = tip.weight(offset, radius, angle, i, (x, y), round);
                let a = &mut alpha[(y * width + x) as usize];
                *a = a.max(weight);
            }
        }
    }
    alpha
        .into_iter()
        .flat_map(|a| [230, 230, 230, (a.clamp(0.0, 1.0) * 255.0) as u8])
        .collect()
}

/// A steady pseudo-random number, 0 to 1, from two whole numbers.
pub(crate) fn hash(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// How bristles lie in brushes from decision 0337 on.
const BRISTLES: f32 = 9.0;
const DRY_BRISTLES: f32 = 14.0;

/// How far a pen may lean before its bristles take notice, and where they
/// lean fully (0 upright, 1 flat): a pen held to write leans about a third
/// of the way over, and paints as an upright one.
const LEANS: (f32, f32) = (0.4, 0.75);

/// How long a dry bristle's streaks and gaps are, in the brush's radii: many
/// times a bristle's width, so they read as lines along the stroke.
const STREAK: f32 = 1.1;

/// How far before and behind its middle a dry brush touches in full, in its
/// radii.
const STRIP: f32 = 0.3;

/// A line that wanders between 0 and 1, evenly random at whole places, for
/// bristle `which`.
fn wander(at: f32, which: u32, salt: u32) -> f32 {
    let whole = at.floor();
    let t = at - whole;
    let t = t * t * (3.0 - 2.0 * t);
    let height = |i: f32| hash(which.wrapping_mul(31).wrapping_add(salt), i as i32 as u32);
    height(whole) + (height(whole + 1.0) - height(whole)) * t
}

/// How far a stroke has gone at its next dab, in the brush's radii: `gone`
/// at the last one, at `last` with its radius, and the next at `at`.
pub fn gone_on(gone: f32, last: Option<(glam::Vec3, f32)>, at: glam::Vec3, radius: f32) -> f32 {
    let by = last.map_or(0.0, |(place, was)| {
        place.distance(at) / ((radius + was) * 0.5).max(1e-6)
    });
    if by.is_finite() { gone + by } else { gone }
}

/// A dab as its tip lays it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TipDab {
    /// Its radius, in the units of a texel's offset.
    pub(crate) radius: f32,
    /// Which way the stroke goes, as a sine and a cosine.
    pub(crate) turn: (f32, f32),
    /// Its number in the stroke, and the stroke's own.
    pub(crate) seed: u32,
    pub(crate) stroke: u32,
    /// How the pen leans, along the stroke and across it.
    pub(crate) lean: Vec2,
    /// How far the stroke had gone when it was laid, in its radii.
    pub(crate) gone: f32,
    /// Whether across lies the other way round (mirror painting's other
    /// side, flat on the texture).
    pub(crate) flipped: bool,
}

/// A texel as a tip sees it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TipTexel {
    /// How far it lies from the dab's middle.
    pub(crate) offset: Vec2,
    /// How wide it is, in the same units.
    pub(crate) size: f32,
    /// How much the plain round brush covers it.
    pub(crate) round: f32,
    /// How much of the grain's width it is.
    pub(crate) of_grain: f32,
}

impl Tip {
    /// Whether it catches on the grain.
    pub fn has_grain(self) -> bool {
        self == Self::Chalk
    }

    /// How much of a texel the tip lays, 0 to 1, for strokes from decision
    /// 0337 on: `grain` is how high the shape's grain stands there.
    pub(crate) fn lays(self, dab: &TipDab, texel: &TipTexel, grain: impl Fn() -> f32) -> f32 {
        let round = texel.round;
        if self == Self::Round || (round <= 0.0 && self != Self::Spatter) {
            return round;
        }
        // Where the grain stands higher than `least`, softly over a texel.
        let above = |least: f32| {
            let soft = (texel.of_grain * 0.5).clamp(0.04, 0.5);
            let t = ((grain() - least) / soft * 0.5 + 0.5).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        match self {
            Self::Round => round,
            // Solid in the middle, breaking up toward the edge.
            Self::Chalk => round.max(0.35 * (round * 8.0).min(1.0)) * above(0.75 * (1.0 - round)),
            Self::Bristle | Self::DryBrush => {
                let (sin, cos) = dab.turn;
                let mut across = (-texel.offset.x * sin + texel.offset.y * cos) / dab.radius;
                if dab.flipped {
                    across = -across;
                }
                let many = if self == Self::DryBrush {
                    DRY_BRISTLES
                } else {
                    BRISTLES
                };
                let place = (across * 0.5 + 0.5) * many;
                let which = (place.floor().max(0.0) as u32).wrapping_add(dab.stroke << 5);
                // Each bristle a soft line somewhere in its share, with its
                // own width and strength.
                let middle = 0.35 + 0.3 * hash(which, 3);
                let wide = middle.min(1.0 - middle) * (0.8 + 0.4 * hash(which, 7)).min(1.0);
                let within = (place - place.floor() - middle) / wide;
                let line = (1.0 - within * within).max(0.0);
                // Too fine for the texels: an even tone.
                let texels = dab.radius * 2.0 / many / texel.size.max(1e-9);
                let line = 0.5 + (line - 0.5) * ((texels - 1.0) * 0.5).clamp(0.0, 1.0);
                let mut out = round * line * (0.55 + 0.45 * hash(which, 17));
                // A leaning pen presses the bristles on the side it leans to
                // and lifts the others.
                let lean = dab.lean.length();
                let leans = ((lean - LEANS.0) / (LEANS.1 - LEANS.0)).clamp(0.0, 1.0);
                if leans > 0.0 {
                    let to_side = dab.lean.y / lean;
                    let away = (-across * to_side.signum()).clamp(0.0, 1.0);
                    out *= 1.0 - leans * to_side.abs() * away * (2.0 - away);
                }
                if self == Self::DryBrush {
                    let along = (texel.offset.x * cos + texel.offset.y * sin) / dab.radius;
                    // Only a strip across the stroke touches the surface at
                    // once, so on a bend the streaks bend along with it. (The
                    // first dab is whole: a tap shows the brush.)
                    if dab.seed > 0 {
                        let t = ((along.abs() - STRIP) / STRIP).clamp(0.0, 1.0);
                        out *= 1.0 - t * t * (3.0 - 2.0 * t);
                    }
                    // Each bristle runs dry and picks up again as it goes: a
                    // long streak, a shorter gap, and its ends a little
                    // ragged. A brush on its side skips more.
                    let gone = dab.gone + along;
                    let load = wander(gone / STREAK, which, 41) * 0.75
                        + wander(gone / STREAK * 3.7, which, 43) * 0.25;
                    let dry = 0.33 + 0.16 * (hash(which, 29) - 0.5) + 0.15 * leans;
                    let soft = (texel.size / dab.radius / STREAK).clamp(0.05, 0.5);
                    let t = ((load - dry) / soft * 0.5 + 0.5).clamp(0.0, 1.0);
                    out *= t * t * (3.0 - 2.0 * t);
                }
                out
            }
            Self::Spatter => {
                let seed = dab.seed ^ dab.stroke.wrapping_mul(0x9E37);
                (0..10u32)
                    .map(|i| {
                        let a = hash(seed, i * 2) * std::f32::consts::TAU;
                        let r = hash(seed, i * 2 + 1).sqrt() * dab.radius * 0.85;
                        let speck = dab.radius * (0.08 + 0.1 * hash(seed ^ 0x55, i));
                        let mut at = Vec2::new(a.cos(), a.sin()) * r;
                        if dab.flipped {
                            at.x = -at.x;
                        }
                        let distance = texel.offset.distance(at);
                        crate::brush::edge(distance, speck * 0.6, speck, texel.size)
                    })
                    .fold(0.0, f32::max)
            }
        }
    }
}

/// The texture's grain at a texel, 0 to 1, for strokes from before decision
/// 0337: a little smooth noise, the
/// same wherever and whenever it is painted.
fn grain(x: u32, y: u32) -> f32 {
    let cell = |cx: u32, cy: u32| hash(cx, cy.wrapping_mul(7919));
    let (fx, fy) = (x as f32 / 2.0, y as f32 / 2.0);
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (tx, ty) = (fx - fx.floor(), fy - fy.floor());
    let top = cell(x0, y0) * (1.0 - tx) + cell(x0 + 1, y0) * tx;
    let bottom = cell(x0, y0 + 1) * (1.0 - tx) + cell(x0 + 1, y0 + 1) * tx;
    (top * (1.0 - ty) + bottom * ty) * 0.75 + hash(x, y) * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coverage(tip: Tip) -> (usize, usize) {
        // How many texels a dab of radius 20 touches, and in how many
        // places across its middle line (how broken it is).
        let mut touched = 0;
        for y in 0..40u32 {
            for x in 0..40u32 {
                let offset = Vec2::new(x as f32 - 20.0, y as f32 - 20.0);
                let round = (1.0 - offset.length() / 20.0).clamp(0.0, 1.0);
                if tip.weight(offset, 20.0, 0.0, 3, (x, y), round) > 0.05 {
                    touched += 1;
                }
            }
        }
        let mut runs = 0;
        let mut inside = false;
        for y in 0..40u32 {
            let offset = Vec2::new(0.0, y as f32 - 20.0);
            let round = (1.0 - offset.length() / 20.0).max(0.0);
            let on = tip.weight(offset, 20.0, 0.0, 3, (20, y), round) > 0.05;
            if on && !inside {
                runs += 1;
            }
            inside = on;
        }
        (touched, runs)
    }

    #[test]
    fn each_tip_has_its_own_shape() {
        let (round, round_runs) = coverage(Tip::Round);
        assert_eq!(round_runs, 1, "a round dab is whole");
        let (chalk, _) = coverage(Tip::Chalk);
        assert!(
            chalk < round && chalk > round / 4,
            "chalk is broken: {chalk} of {round}"
        );
        let (_, bristle_runs) = coverage(Tip::Bristle);
        assert!(
            bristle_runs >= 4,
            "bristles are separate lines: {bristle_runs}"
        );
        let (dry, _) = coverage(Tip::DryBrush);
        let (bristle, _) = coverage(Tip::Bristle);
        assert!(dry < bristle, "a dry brush skips: {dry} of {bristle}");
        let (spatter, _) = coverage(Tip::Spatter);
        assert!(spatter > 0 && spatter < round / 2, "specks: {spatter}");
    }

    #[test]
    fn previews_show_a_stroke_for_every_tip() {
        for tip in Tip::ALL {
            let image = preview(tip, 0.8, 96, 40);
            assert_eq!(image.len(), 96 * 40 * 4);
            let shown = image.chunks(4).filter(|p| p[3] > 0).count();
            assert!(shown > 40, "{tip:?}: {shown}");
        }
    }

    #[test]
    fn grain_stays_on_the_texture_and_tips_save_by_number() {
        assert_eq!(grain(10, 20), grain(10, 20));
        assert!((0.0..=1.0).contains(&grain(12345, 678)));
        for tip in Tip::ALL {
            assert_eq!(Tip::from_index(tip.index()), Some(tip));
        }
        assert_eq!(Tip::from_index(99), None);
        assert_eq!(Tip::Round.weight(Vec2::ZERO, 0.0, 0.0, 0, (0, 0), 1.0), 0.0);
    }
}
