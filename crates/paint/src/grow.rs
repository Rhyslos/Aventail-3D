//! Dabs that grow from their stroke, as leaves from a branch
//! ([decision 0351](../../../docs/decisions/0351-leaves-that-grow.md)): the
//! foot of a picture tip, a leaf's stalk, lies on the middle of the stroke,
//! and the tip points outward, leaning the way the stroke goes. Some lie
//! over the stroke itself, and the last one, at its end, points along it.
//!
//! What each dab does is told as the stroke is painted and kept with it
//! ([`Sprout`]), so the same leaves grow in the same places when it is
//! painted again.

use crate::brush::{Brush, BrushKind};
use crate::form::{Turns, Varied};
use crate::tip::{Tip, hash};
use crate::tip_picture::TipPicture;
use glam::Vec2;
use std::collections::VecDeque;

/// Which side of the stroke dabs grow on, as one goes along it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Side {
    /// Left and right in turn: the standard.
    #[default]
    Both,
    /// All on the left.
    Left,
    /// All on the right.
    Right,
}

impl Side {
    /// Every one, in the order saved files number them.
    pub const ALL: [Self; 3] = [Self::Both, Self::Left, Self::Right];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u8
    }

    /// The one saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

/// How a picture tip's dabs grow from the stroke.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grow {
    /// On which side.
    pub side: Side,
    /// How far out from the way the stroke goes they point, in degrees: 0
    /// along it, 90 straight out.
    pub lean: f32,
    /// How many of them lie over the stroke itself, 0 to 1.
    pub over: f32,
}

impl Default for Grow {
    fn default() -> Self {
        Self {
            side: Side::Both,
            lean: 50.0,
            over: 0.25,
        }
    }
}

/// [`Grow::over`] is counted in this many parts, so that which dabs lie on
/// top is told in whole numbers, the same on every computer.
const PARTS: u64 = 1000;

impl Grow {
    /// The furthest out dabs lean, in degrees.
    pub const MOST_LEAN: f32 = 90.0;

    /// The same, its numbers kept in range.
    pub fn clamped(&self) -> Self {
        let standard = Self::default();
        let within = |v: f32, most: f32, else_: f32| {
            if v.is_finite() {
                v.clamp(0.0, most)
            } else {
                else_
            }
        };
        Self {
            side: self.side,
            lean: within(self.lean, Self::MOST_LEAN, standard.lean),
            over: within(self.over, 1.0, standard.over),
        }
    }

    /// What dab `n` of stroke `stroke` does. Those on top come one in each
    /// run of as many as there are to one of them, somewhere in it: never
    /// many on end, and never at even steps either. The others take the
    /// sides in turn, whatever lies on top between them.
    pub fn sprout(&self, stroke: u32, n: u32) -> Sprout {
        let over = (f64::from(self.over.clamp(0.0, 1.0)) * PARTS as f64).round() as u64;
        let n = u64::from(n);
        let before = if over == 0 {
            0
        } else {
            let run = n * over / PARTS;
            let (from, to) = (
                (run * PARTS).div_ceil(over),
                ((run + 1) * PARTS).div_ceil(over),
            );
            let pick = f64::from(hash(stroke ^ 0x6C65_6166, run as u32));
            let on_top = from + ((pick * (to - from) as f64) as u64).min(to - from - 1);
            if n == on_top {
                return Sprout::Over;
            }
            run + u64::from(n > on_top)
        };
        match self.side {
            Side::Left => Sprout::Left,
            Side::Right => Sprout::Right,
            Side::Both if (n - before + u64::from(stroke)).is_multiple_of(2) => Sprout::Left,
            Side::Both => Sprout::Right,
        }
    }

    /// One dab on each side it uses: what the brush's outline shows.
    pub fn sides(&self) -> &'static [Sprout] {
        match self.side {
            Side::Both => &[Sprout::Left, Sprout::Right],
            Side::Left => &[Sprout::Left],
            Side::Right => &[Sprout::Right],
        }
    }
}

/// What one dab of a stroke does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Sprout {
    /// It lies on the stroke with its middle, as any dab.
    #[default]
    None,
    /// It grows to the left of the way the stroke goes.
    Left,
    /// To the right.
    Right,
    /// It lies over the stroke, pointing along it with a little turn.
    Over,
    /// The last one, pointing the way the stroke goes.
    End,
}

impl Sprout {
    /// Every one, in the order saved files number them.
    pub const ALL: [Self; 5] = [Self::None, Self::Left, Self::Right, Self::Over, Self::End];

    /// Its number in saved files.
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u8
    }

    /// The one saved as `index`, if known.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }
}

/// Where a tip's picture is held by, and which way it grows from there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Foot {
    /// Its place in the picture, -1 to 1 across it, right and up.
    pub at: Vec2,
    /// How far the way it grows is turned from up, in radians,
    /// anticlockwise.
    pub turned: f32,
}

impl Default for Foot {
    /// The bottom's middle, growing up.
    fn default() -> Self {
        Self {
            at: Vec2::NEG_Y,
            turned: 0.0,
        }
    }
}

/// How far a dab on top is turned from the way the stroke goes at most, in
/// radians.
const A_LITTLE: f32 = 0.24;

/// How much of what a brush's angle varies by a growing dab is turned: at
/// most an eighth of a turn, or it wouldn't point outward any more.
const TURNS_LESS: f32 = 0.25;

impl Brush {
    /// How its dabs grow from the stroke, if they do. (What a smudge carries
    /// goes with it in one piece, and the seam blend brush stays on its
    /// seam.)
    pub fn growing(&self) -> Option<&Grow> {
        let can = self.tip == Tip::Picture
            && !matches!(self.kind, BrushKind::Smudge | BrushKind::SeamBlend);
        self.form.grow.as_ref().filter(|_| can)
    }

    /// Which way its tip's top points: with the stroke for one that grows
    /// from it, whatever its form says.
    pub fn turns(&self) -> Turns {
        match self.growing() {
            Some(_) => Turns::Stroke,
            None => self.form.turns,
        }
    }

    /// How far its tip is turned from there, in degrees.
    pub fn turned(&self) -> f32 {
        match self.growing() {
            Some(_) => 0.0,
            None => self.form.angle,
        }
    }

    /// How dab `dab`, which does `sprout`, differs from the brush, with how
    /// its middle lies from the stroke when it grows from it.
    pub(crate) fn varied(&self, dab: u32, sprout: Sprout) -> Varied {
        let by = self.form.vary.of(self.kind, self.seed, dab);
        let Some(grow) = self.growing() else {
            return by;
        };
        let lean = grow.lean.to_radians();
        let varies = by.turn * TURNS_LESS;
        let points = match sprout {
            Sprout::None => return by,
            Sprout::Left => lean + varies,
            Sprout::Right => -lean + varies,
            Sprout::Over => {
                (hash(self.seed ^ 0x746F_7021, dab) * 2.0 - 1.0) * A_LITTLE + varies
            }
            Sprout::End => 0.0,
        };
        let turn = points - self.foot.turned;
        // Its top and its right, along the stroke and down across it.
        let (sin, cos) = turn.sin_cos();
        let (up, right) = (Vec2::new(cos, -sin), Vec2::new(sin, cos));
        let foot = right * self.foot.at.x + up * self.foot.at.y * self.form.roundness;
        Varied {
            turn,
            place: -foot * by.size,
            ..by
        }
    }

    /// It without variation: the brush itself, not one dab of it.
    pub(crate) fn like_itself(&self) -> Self {
        let mut whole = *self;
        whole.form.vary = crate::Vary::default();
        whole
    }

    /// It with its dabs held where `picture` is, its tip's.
    pub fn with_foot(&self, picture: Option<&TipPicture>) -> Self {
        Self {
            foot: picture.map_or_else(Foot::default, TipPicture::foot),
            ..*self
        }
    }

    /// How many dabs after one on top still have their feet under it: it is
    /// laid once they are.
    fn feet_under(&self) -> u32 {
        // From its foot to its top, in the brush's widths.
        let long = (1.0 - self.foot.at.y).clamp(0.0, 2.0) * 0.5 * self.form.roundness;
        (long / self.spacing.clamp(0.01, 4.0)) as u32
    }
}

/// How far apart a stroke's dabs lie, when that varies: a growing brush's
/// place moves the feet of its dabs along the stroke, never off it.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Gaps {
    /// How much they differ, 0 to 1 of the gap.
    much: f32,
    stroke: u32,
    /// How many dabs there were so far.
    laid: u32,
}

impl Gaps {
    /// How much gaps differ at most: two dabs never fall together.
    const MOST: f32 = 0.8;

    /// The gaps of a stroke of `brush`, after as many dabs as before.
    pub fn of(self, brush: &Brush) -> Self {
        let place = brush.growing().map_or(0.0, |_| brush.form.vary.place);
        Self {
            much: place.clamp(0.0, 1.0) * Self::MOST,
            stroke: brush.seed,
            laid: self.laid,
        }
    }

    /// The next one, beside the brush's own: 1 for all alike.
    pub fn next(&self) -> f32 {
        if self.much > 0.0 {
            1.0 + self.much * (hash(self.stroke ^ 0x6761_7073, self.laid) * 2.0 - 1.0)
        } else {
            1.0
        }
    }

    /// Goes on to the one after.
    pub(crate) fn on(&mut self) {
        self.laid = self.laid.wrapping_add(1);
    }
}

/// The order a stroke's dabs are laid in as it is painted: one that lies on
/// top waits until those whose feet are under it are laid, so it covers them
/// and nothing already laid changes.
#[derive(Debug, Clone)]
pub struct Order<T> {
    found: u32,
    /// Those that wait, each with the number of the dab it is laid after.
    held: VecDeque<(u32, T)>,
}

impl<T> Default for Order<T> {
    fn default() -> Self {
        Self {
            found: 0,
            held: VecDeque::new(),
        }
    }
}

impl<T> Order<T> {
    /// The next dab of a stroke of `brush` is found: `lay` takes what is laid
    /// now, in order.
    pub fn found(&mut self, brush: &Brush, dab: T, lay: &mut Vec<(T, Sprout)>) {
        let Some(grow) = brush.growing() else {
            lay.push((dab, Sprout::None));
            return;
        };
        let n = self.found;
        self.found = n.saturating_add(1);
        match grow.sprout(brush.seed, n) {
            Sprout::Over => self.held.push_back((n + brush.feet_under(), dab)),
            sprout => lay.push((dab, sprout)),
        }
        while self.held.front().is_some_and(|(after, _)| *after <= n) {
            lay.extend(self.held.pop_front().map(|(_, dab)| (dab, Sprout::Over)));
        }
    }

    /// The stroke ends: those that wait are laid, and `last` at its end.
    pub fn end(&mut self, last: Option<T>, lay: &mut Vec<(T, Sprout)>) {
        lay.extend(self.held.drain(..).map(|(_, dab)| (dab, Sprout::Over)));
        lay.extend(last.map(|dab| (dab, Sprout::End)));
    }
}

#[cfg(test)]
mod tests;
