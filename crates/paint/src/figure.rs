//! Clean shapes ([decision 0350](../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! a rectangle, an ellipse or a polygon laid as paint, once or in a row of
//! copies. A [`Figure`] lies on a flat: the view it was drawn in, in screen
//! points, or the texture, in texture widths. A texel asks how far inside
//! its place on that flat is, and is covered by as much of it as the
//! figure's edge leaves, so the edge is one texel wide on a texture of any
//! size, however the surface is turned.

use glam::Vec2;
use std::sync::Arc;

mod edges;

use edges::Edges;

/// The most copies in a row.
pub const MAX_COPIES: u32 = 100;

/// The most corners a polygon may have.
pub const MAX_CORNERS: usize = 4096;

/// The furthest a figure reaches on its flat, in the flat's units.
const FURTHEST: f32 = 1.0e7;

/// What a figure is.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum FigureKind {
    /// A rectangle, its corners round if it says so.
    #[default]
    Rectangle,
    /// An ellipse, or a circle.
    Ellipse,
    /// The polygon through these corners, each from -1 to 1 across and down
    /// the figure's box. Where its line crosses itself, what it goes round
    /// twice is left out.
    Polygon(Arc<Vec<Vec2>>),
}

/// A shape to paint: what it is, and how it lies on its flat (across, and
/// down).
#[derive(Debug, Clone, PartialEq)]
pub struct Figure {
    /// What it is.
    pub kind: FigureKind,
    /// The middle of its box.
    pub centre: Vec2,
    /// Half as wide and half as high as its box.
    pub half: Vec2,
    /// How far it is turned, in radians, clockwise as it is seen.
    pub turn: f32,
    /// How round a rectangle's corners are: 0 sharp, 1 as round as they go.
    pub corner: f32,
    /// How far in from its edge it gets to full strength, as a share of the
    /// way to the middle of its shorter side: 0 for a clean edge.
    pub soft: f32,
    /// How many there are in a row.
    pub copies: u32,
    /// From one of a row to the next.
    pub step: Vec2,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            kind: FigureKind::Rectangle,
            centre: Vec2::ZERO,
            half: Vec2::ONE,
            turn: 0.0,
            corner: 0.0,
            soft: 0.0,
            copies: 1,
            step: Vec2::ZERO,
        }
    }
}

/// A stretch of a figure's outline without a corner in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stretch {
    /// The places it goes through.
    pub points: Vec<Vec2>,
    /// Whether the outline begins anew with it: another copy.
    pub begins: bool,
}

/// Where a line turns by more than this (its cosine), it has a corner.
const CORNER: f32 = 0.86;

impl Figure {
    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        let near = |v: Vec2| v.is_finite() && v.abs().max_element() <= FURTHEST;
        let shares = [self.corner, self.soft];
        let corners = match &self.kind {
            FigureKind::Polygon(corners) => {
                (3..=MAX_CORNERS).contains(&corners.len())
                    && corners
                        .iter()
                        .all(|p| p.is_finite() && p.abs().max_element() <= 1.001)
            }
            _ => true,
        };
        corners
            && near(self.centre)
            && near(self.half)
            && self.half.min_element() >= 0.0
            && near(self.step)
            && self.turn.is_finite()
            && shares.iter().all(|s| (0.0..=1.0).contains(s))
            && (1..=MAX_COPIES).contains(&self.copies)
    }

    /// How round its corners are, on its flat.
    fn radius(&self) -> f32 {
        match self.kind {
            FigureKind::Rectangle => self.half.min_element() * self.corner,
            _ => 0.0,
        }
    }

    /// Where a place in its box (from its middle, not turned) lies in the
    /// `copy`th of the row.
    pub fn place(&self, inside: Vec2, copy: u32) -> Vec2 {
        self.centre + self.step * copy as f32 + Vec2::from_angle(self.turn).rotate(inside)
    }

    /// The corners of its box, the upper left first, clockwise.
    pub fn corners(&self, copy: u32) -> [Vec2; 4] {
        [
            Vec2::new(-1.0, -1.0),
            Vec2::new(1.0, -1.0),
            Vec2::ONE,
            Vec2::new(-1.0, 1.0),
        ]
        .map(|c| self.place(c * self.half, copy))
    }

    /// The box round all of it, on its flat.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for corner in [0, self.copies.max(1) - 1]
            .map(|n| self.corners(n))
            .concat()
        {
            lo = lo.min(corner);
            hi = hi.max(corner);
        }
        (lo, hi)
    }

    /// One copy's outline round its middle, not turned, as a closed line:
    /// `fine` is how far a round one may be off. The last place isn't the
    /// first again.
    fn around(&self, fine: f32) -> Vec<Vec2> {
        // How many straight pieces a full turn of `radius` takes.
        let pieces = |radius: f32| {
            let off = (fine / radius.max(1e-9)).clamp(1e-5, 0.5);
            let each = (1.0 - off).acos() * 2.0;
            (std::f32::consts::TAU / each).ceil().clamp(12.0, 720.0) as u32
        };
        match &self.kind {
            FigureKind::Polygon(corners) => corners.iter().map(|c| *c * self.half).collect(),
            FigureKind::Ellipse => {
                let n = pieces(self.half.max_element());
                (0..n)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / n as f32;
                        // From the top, clockwise.
                        Vec2::new(a.sin(), -a.cos()) * self.half
                    })
                    .collect()
            }
            FigureKind::Rectangle => {
                let r = self.radius();
                let inner = self.half - r;
                let quarter = std::f32::consts::FRAC_PI_2;
                let n = if r > 0.0 { pieces(r).div_ceil(4) } else { 0 };
                let corners = [
                    Vec2::new(-1.0, -1.0),
                    Vec2::new(1.0, -1.0),
                    Vec2::ONE,
                    Vec2::new(-1.0, 1.0),
                ];
                let mut out = Vec::new();
                for (k, corner) in corners.into_iter().enumerate() {
                    let middle = corner * inner;
                    if n == 0 {
                        out.push(middle);
                        continue;
                    }
                    for i in 0..=n {
                        let a = quarter * (k as f32 + 2.0 + i as f32 / n as f32);
                        out.push(middle + Vec2::from_angle(a) * r);
                    }
                }
                out.dedup_by(|a, b| a.distance(*b) < 1e-6 * (1.0 + r));
                out
            }
        }
    }

    /// Its outline, one stretch after another between corners, for a brush
    /// to follow: every copy's, each all the way round. `fine` is how far a
    /// round one may be off.
    pub fn outline(&self, fine: f32) -> Vec<Stretch> {
        let mut round = self.around(fine);
        round.dedup_by(|a, b| a.distance_squared(*b) < 1e-12);
        while round.len() > 1
            && round.first().map(|p| p.distance(round[round.len() - 1])) < Some(1e-6)
        {
            round.pop();
        }
        let n = round.len();
        if n < 2 {
            return Vec::new();
        }
        let way = |i: usize| (round[(i + 1) % n] - round[i % n]).normalize_or_zero();
        let turns = |i: usize| way((i + n - 1) % n).dot(way(i)) < CORNER;
        // Beginning at a corner, if it has any.
        let first = (0..n).find(|i| turns(*i)).unwrap_or(0);
        let mut stretches: Vec<Vec<Vec2>> = vec![vec![round[first]]];
        for k in 1..=n {
            let i = (first + k) % n;
            if let Some(last) = stretches.last_mut() {
                last.push(round[i]);
            }
            if k < n && turns(i) {
                stretches.push(vec![round[i]]);
            }
        }
        (0..self.copies.max(1))
            .flat_map(|copy| {
                stretches.iter().enumerate().map(move |(i, s)| Stretch {
                    points: s.iter().map(|p| self.place(*p, copy)).collect(),
                    begins: i == 0,
                })
            })
            .collect()
    }

    /// Made ready to be asked about many places.
    pub fn ready(&self) -> ReadyFigure {
        let edges = match self.kind {
            FigureKind::Polygon(_) => Some(Edges::of(self.around(0.0))),
            _ => None,
        };
        let far = match self.kind {
            FigureKind::Ellipse => self.half.max_element(),
            _ => self.half.length(),
        };
        ReadyFigure {
            kind: match self.kind {
                FigureKind::Ellipse => Round::Ellipse,
                FigureKind::Rectangle => Round::Rectangle(self.radius()),
                FigureKind::Polygon(_) => Round::Edges,
            },
            edges,
            half: self.half,
            centre: self.centre,
            turn: Vec2::from_angle(self.turn),
            soft: self.soft * self.half.min_element(),
            thin: self.half.min_element(),
            copies: self.copies.clamp(1, MAX_COPIES),
            step: self.step,
            far,
        }
    }
}

/// How a figure is measured.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Round {
    /// With its corners this round.
    Rectangle(f32),
    Ellipse,
    Edges,
}

/// A figure made ready to be asked how much of a texel it covers.
#[derive(Debug, Clone)]
pub struct ReadyFigure {
    kind: Round,
    edges: Option<Edges>,
    half: Vec2,
    centre: Vec2,
    /// Its turn, as cosine and sine.
    turn: Vec2,
    /// How far in from the edge full strength begins.
    soft: f32,
    /// Half its shorter side.
    thin: f32,
    copies: u32,
    step: Vec2,
    /// How far from its middle one copy reaches.
    far: f32,
}

impl ReadyFigure {
    /// How much of a texel at `at` it covers, 0 to 1, a texel across and
    /// one down being `spans` on its flat.
    pub fn cover(&self, at: Vec2, spans: [Vec2; 2]) -> f32 {
        let widest = spans[0].length() + spans[1].length();
        let from = at - self.centre;
        if self.copies == 1 {
            return self.one(from, spans, widest);
        }
        // The copies near enough to reach the texel: those whose middles lie
        // within its reach along the row.
        let reach = self.far + widest;
        let along = self.step.length_squared();
        let (first, last) = if along > 1e-12 {
            let middle = from.dot(self.step) / along;
            let by = reach / along.sqrt();
            ((middle - by).ceil().max(0.0), (middle + by).floor())
        } else {
            (0.0, 0.0)
        };
        let last = last.min(self.copies as f32 - 1.0);
        let mut most = 0.0f32;
        let mut n = first;
        while n <= last && most < 1.0 {
            most = most.max(self.one(from - self.step * n, spans, widest));
            n += 1.0;
        }
        most
    }

    /// How much of a texel `from` the middle of one copy that covers.
    fn one(&self, from: Vec2, spans: [Vec2; 2], widest: f32) -> f32 {
        let far = self.far + widest;
        if from.length_squared() > far * far {
            return 0.0;
        }
        // As it lies when it isn't turned.
        let back = |v: Vec2| Vec2::new(self.turn.dot(v), self.turn.perp_dot(v));
        let p = back(from);
        let (distance, out) = match self.kind {
            Round::Rectangle(r) => rectangle(p, self.half, r),
            Round::Ellipse => ellipse(p, self.half),
            Round::Edges => match &self.edges {
                Some(edges) => edges.distance(p),
                None => return 0.0,
            },
        };
        // How far a texel spans across the edge.
        let across = Vec2::new(back(spans[0]).dot(out), back(spans[1]).dot(out));
        let wide = across.length().max(1e-12);
        let t = (0.5 - (distance + self.soft * 0.5) / (self.soft + wide)).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let share = self.soft / (self.soft + wide);
        let cover = t + (smooth - t) * share;
        // One thinner than a texel covers as much less of it.
        let thin = 2.0 * self.thin / wide;
        if thin < 1.0 && self.kind != Round::Edges {
            cover * (thin / (0.5 + thin * 0.5))
        } else {
            cover
        }
    }
}

/// How far `p` is outside a rectangle's edge (inside: less than 0), its
/// corners `r` round, and which way leads out there.
fn rectangle(p: Vec2, half: Vec2, r: f32) -> (f32, Vec2) {
    let side = Vec2::new(p.x.signum(), p.y.signum());
    let q = p.abs() - (half - r);
    if q.x > 0.0 && q.y > 0.0 {
        let length = q.length();
        return (length - r, q / length.max(1e-12) * side);
    }
    if q.x > q.y {
        (q.x - r, Vec2::new(side.x, 0.0))
    } else {
        (q.y - r, Vec2::new(0.0, side.y))
    }
}

/// The same for an ellipse: exact at its edge and for a circle, and close
/// near it.
fn ellipse(p: Vec2, half: Vec2) -> (f32, Vec2) {
    let half = half.max(Vec2::splat(1e-9));
    let near = (p / half).length();
    let steep = p / (half * half);
    let slope = steep.length();
    if slope < 1e-12 || near < 1e-6 {
        return (-half.min_element(), Vec2::X);
    }
    (near * (near - 1.0) / slope, steep / slope)
}

#[cfg(test)]
mod tests;
