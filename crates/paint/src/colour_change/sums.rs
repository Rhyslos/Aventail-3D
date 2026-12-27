//! What a Colour change does to one colour.
//!
//! Worked out in OKLab ([decision 0348](../../../../docs/decisions/0348-colour-change-layers.md)):
//! a colour is how light it looks and, apart from that, its hue and how
//! strong it is. So turning the hue leaves the light and shade of a
//! painting alone, and lightness doesn't change a hue. Light and dark are
//! moved along curves that hold on to black and white ([`bias`]), so two
//! shades that differ never come out the same; and a colour is made as
//! strong as can be shown at most, coming nearer to that the further it is
//! pushed ([`held_back`]).

use super::{ColourChange, ColourSwap};
use glam::Vec2;
use matgraph::{from_oklab, light_of_oklab, oklab};

/// A colour being changed.
#[derive(Debug, Clone, Copy)]
pub(super) struct Point {
    /// How light it looks, 0 to 1.
    light: f32,
    /// Its hue (the way it points) and how strong it is (how far).
    colour: Vec2,
    /// How strong it may be without being held back: as it was painted, as
    /// a share of the strongest that can be shown.
    free: f32,
}

impl Point {
    /// The sRGB colour `c`, 0 to 1.
    pub(super) fn of(c: [f32; 3]) -> Self {
        let [light, a, b] = oklab(c);
        let light = light.clamp(0.0, 1.0);
        let colour = Vec2::new(a, b);
        Self {
            light,
            colour,
            free: share(light, colour),
        }
    }
}

/// The strongest a colour of hue `way` (unit length) can be shown at
/// `light`.
fn strongest(light: f32, way: Vec2) -> f32 {
    // On the way to the strongest blues a colour leaves what can be shown by
    // a hair and comes back; that hair isn't the end of the way. (It grows
    // with the light, as the third power, like all that is shown.)
    let hair = (0.008 * light * light * light).min(8e-4);
    let fits = |strength: f32| {
        let c = light_of_oklab([light, way.x * strength, way.y * strength]);
        c.iter().all(|v| (-hair..=1.0001).contains(v))
    };
    let (mut low, mut high) = (0.0f32, 0.4);
    for _ in 0..13 {
        let middle = (low + high) * 0.5;
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// How strong `colour` is, as a share of the strongest that can be shown.
fn share(light: f32, colour: Vec2) -> f32 {
    let strength = colour.length();
    if strength < 1e-5 {
        return 0.0;
    }
    strength / strongest(light, colour / strength).max(1e-4)
}

/// `t` (0 to 1) bent up (`k` over 1) or down, its ends held: near 0 it goes
/// `k` times as fast. Bending by `1 / k` takes it back.
fn bias(t: f32, k: f32) -> f32 {
    k * t / (1.0 + (k - 1.0) * t)
}

/// Where light and dark part for the contrast: half-grey as painted.
const MIDDLE: f32 = 0.6;

/// `light` further from the middle (`k` over 1) or nearer to it.
fn contrasted(light: f32, k: f32) -> f32 {
    if light < MIDDLE {
        MIDDLE * bias(light / MIDDLE, 1.0 / k)
    } else {
        1.0 - (1.0 - MIDDLE) * bias((1.0 - light) / (1.0 - MIDDLE), 1.0 / k)
    }
}

/// [`bias`] for the dark parts, the light ones left more and more alone.
fn dark_parts(light: f32, k: f32) -> f32 {
    light + (bias(light, k) - light) * (1.0 - light).powi(2)
}

/// How strong a colour is after its light went from `from` to `to`: darker,
/// it fades as a thing in the shade does; lighter, it gives way to white.
fn strength_with_light(from: f32, to: f32) -> f32 {
    const NONE: f32 = 1e-3;
    let share = |to: f32, from: f32| {
        if from > NONE {
            (to / from).max(1e-6)
        } else {
            1.0
        }
    };
    share(to, from).powf(0.75) * share(1.0 - to, 1.0 - from).powf(0.25)
}

/// A share `strong` of the strongest colour, held under 1 the further it is
/// over `free`.
fn held_back(strong: f32, free: f32) -> f32 {
    if strong <= free {
        return strong;
    }
    let room = (1.0 - free).max(1e-4);
    let over = (strong - free) / room;
    free + room * over / (1.0 + over)
}

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A swapped colour, ready to be used.
struct Swap {
    from: Point,
    to: Point,
    /// How it is told near: the colour without its light.
    hue: Vec2,
    /// What bends the light of `from` into that of `to`.
    bend: f32,
    /// How strong a colour gets by that alone, at `from`.
    strength: f32,
    /// How far from `from` still goes along.
    reach: f32,
}

/// A colour without its light: the same for every shade of a painted
/// colour, more or less.
fn hue_of(p: Point) -> Vec2 {
    p.colour / p.light.max(0.25)
}

impl Swap {
    fn of(swap: ColourSwap, near: f32) -> Self {
        let point = |c: [u8; 3]| Point::of(c.map(|v| f32::from(v) / 255.0));
        let (from, to) = (point(swap.from), point(swap.to));
        let inside = |light: f32| light.clamp(0.004, 0.996);
        let (l, m) = (inside(from.light), inside(to.light));
        Self {
            from,
            to,
            hue: hue_of(from),
            bend: m * (1.0 - l) / (l * (1.0 - m)),
            strength: strength_with_light(from.light, to.light),
            reach: 0.03 + 0.55 * near.powf(1.5),
        }
    }

    /// How much `p` goes along, 0 to 1. Its light counts a little: a dark
    /// and a light shade are near each other, black and white aren't.
    fn weight(&self, p: Point) -> f32 {
        let light = 0.22 * (p.light - self.from.light);
        let away = (hue_of(p).distance_squared(self.hue) + light * light).sqrt();
        1.0 - smooth(self.reach * 0.4, self.reach, away)
    }

    /// `p` changed as `from` is changed into `to`: turned and strengthened
    /// alike, and as much lighter.
    fn changed(&self, p: Point) -> Point {
        // (No bend moves black or white: from near those it is moved
        // instead.)
        let bends = smooth(0.0, 0.06, self.from.light.min(1.0 - self.from.light));
        let moved = (p.light + self.to.light - self.from.light).clamp(0.0, 1.0);
        let light = moved + (bias(p.light, self.bend) - moved) * bends;
        let gain = (strength_with_light(p.light, light) / self.strength.max(1e-4)).min(4.0);
        // From a colour, by turning and scaling; from a grey, which has no
        // way to turn from, by moving.
        let by = if self.from.colour.length_squared() > 1e-8 {
            self.to
                .colour
                .rotate(Vec2::new(self.from.colour.x, -self.from.colour.y))
                / self.from.colour.length_squared()
        } else {
            Vec2::X
        };
        let turned = by.rotate(p.colour) * gain;
        let moved = self.to.colour * gain + (p.colour - self.from.colour) * 0.5;
        let is_colour = smooth(0.02, 0.06, self.from.colour.length());
        Point {
            light,
            colour: moved.lerp(turned, is_colour),
            free: p.free.max(self.to.free),
        }
    }
}

/// A Colour change's settings, ready to be used on many colours.
pub(super) struct Sums<'a> {
    of: &'a ColourChange,
    swaps: Vec<Swap>,
    turn: Vec2,
    saturate: f32,
    lighten: f32,
    contrast: f32,
    shadows: f32,
    highlights: f32,
}

impl<'a> Sums<'a> {
    pub(super) fn of(of: &'a ColourChange) -> Self {
        Self {
            of,
            swaps: (of.swaps.iter())
                .filter(|s| s.from != s.to)
                .map(|s| Swap::of(*s, of.near))
                .collect(),
            turn: Vec2::from_angle(of.hue.to_radians()),
            saturate: (1.7 * of.saturation).exp2(),
            lighten: (2.2 * of.lightness).exp2(),
            contrast: (1.6 * of.contrast).exp2(),
            shadows: (2.4 * of.shadows).exp2(),
            highlights: (-2.4 * of.highlights).exp2(),
        }
    }

    /// The colours near a swapped one, changed. One near several goes with
    /// each, the nearest by far the most, and no further than the nearest
    /// takes it.
    fn swapped(&self, p: Point) -> Point {
        let weights: Vec<f32> = self.swaps.iter().map(|s| s.weight(p)).collect();
        let nearest = weights.iter().copied().fold(0.0, f32::max);
        if nearest <= 0.0 {
            return p;
        }
        let pull = |w: f32| w / (1.001 - w);
        let all: f32 = weights.iter().map(|w| pull(*w)).sum();
        let mut out = p;
        for (swap, weight) in self.swaps.iter().zip(weights) {
            let to = swap.changed(p);
            let by = pull(weight) / all * nearest;
            out.light += (to.light - p.light) * by;
            out.colour += (to.colour - p.colour) * by;
            out.free += (to.free - p.free) * by;
        }
        out.light = out.light.clamp(0.0, 1.0);
        out
    }

    /// `p` as light as `bend` makes it.
    fn lit(p: Point, bend: impl Fn(f32) -> f32) -> Point {
        let light = bend(p.light).clamp(0.0, 1.0);
        Point {
            light,
            colour: p.colour * strength_with_light(p.light, light),
            free: p.free,
        }
    }

    fn saturated(&self, p: Point) -> Point {
        let now = share(p.light, p.colour);
        if now < 1e-4 {
            return p;
        }
        let to = if self.of.saturation < 0.0 {
            now * (1.0 + self.of.saturation)
        } else {
            bias(now, self.saturate)
        };
        Point {
            colour: p.colour * (to / now),
            free: p.free.max(to),
            ..p
        }
    }

    /// What `p` becomes, sRGB 0 to 1.
    pub(super) fn changed(&self, p: Point) -> [f32; 3] {
        let of = self.of;
        let mut p = if self.swaps.is_empty() {
            p
        } else {
            self.swapped(p)
        };
        if of.run_on {
            p = Point::of(of.run.colour_at(p.light));
        }
        if of.hue != 0.0 {
            p.colour = self.turn.rotate(p.colour);
        }
        if of.saturation != 0.0 {
            p = self.saturated(p);
        }
        if of.lightness != 0.0 {
            p = Self::lit(p, |l| bias(l, self.lighten));
        }
        if of.contrast != 0.0 {
            p = Self::lit(p, |l| contrasted(l, self.contrast));
        }
        if of.shadows != 0.0 {
            p = Self::lit(p, |l| dark_parts(l, self.shadows));
        }
        if of.highlights != 0.0 {
            p = Self::lit(p, |l| 1.0 - dark_parts(1.0 - l, self.highlights));
        }
        let c = shown(p);
        if of.warmth == 0.0 {
            c
        } else {
            warmed(c, p.light, of.warmth)
        }
    }
}

/// `p` as a colour that can be shown.
fn shown(p: Point) -> [f32; 3] {
    let strong = share(p.light, p.colour);
    let by = if strong > p.free {
        held_back(strong, p.free) / strong
    } else {
        1.0
    };
    from_oklab([p.light, p.colour.x * by, p.colour.y * by])
}

/// `c` towards orange, or blue for a `warmth` under 0, as light as `light`:
/// red up and blue down along [`bias`]'s curve, so white and black stay.
fn warmed(c: [f32; 3], light: f32, warmth: f32) -> [f32; 3] {
    let [r, g, b] = c;
    let bend = |v: f32, by: f32| bias(v, (by * warmth).exp2());
    let [_, x, y] = oklab([bend(r, 0.55), bend(g, 0.08), bend(b, -0.75)]);
    let colour = Vec2::new(x, y);
    let by = share(light, colour).max(1.0);
    from_oklab([light, colour.x / by, colour.y / by])
}
