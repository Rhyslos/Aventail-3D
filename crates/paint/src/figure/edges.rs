//! How far a place is from a polygon's line, and on which side: the line's
//! pieces sorted into the squares of a grid, so that only those near a place
//! are asked about. (What that saves isn't measured yet.)

use glam::Vec2;

/// How many squares the grid has each way.
const ACROSS: usize = 32;

/// A polygon's line, sorted into a grid.
#[derive(Debug, Clone)]
pub(super) struct Edges {
    points: Vec<Vec2>,
    lo: Vec2,
    square: Vec2,
    squares: Vec<Square>,
    /// The pieces that may be nearest in each square, one square's after
    /// another.
    near: Vec<u32>,
}

#[derive(Debug, Clone, Copy, Default)]
struct Square {
    from: u32,
    to: u32,
    /// Whether its middle lies inside.
    inside: bool,
}

/// How far `p` is from the piece from `a` to `b`, squared, and the way from
/// there to it.
fn from_piece(p: Vec2, a: Vec2, b: Vec2) -> (f32, Vec2) {
    let along = b - a;
    let t = ((p - a).dot(along) / along.length_squared().max(1e-24)).clamp(0.0, 1.0);
    let by = p - (a + along * t);
    (by.length_squared(), by)
}

/// Which side of the line from `a` through `b` `p` lies on.
fn left(a: Vec2, b: Vec2, p: Vec2) -> bool {
    (b - a).perp_dot(p - a) > 0.0
}

/// Whether the way from `p` to `q` crosses the piece from `a` to `b`: a
/// corner on the way is crossed once, by one of its two pieces.
fn crosses((p, q): (Vec2, Vec2), a: Vec2, b: Vec2) -> bool {
    left(p, q, a) != left(p, q, b) && left(a, b, p) != left(a, b, q)
}

/// Whether `p` lies inside `points`: what is gone round twice is outside.
fn is_inside(points: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    for (i, a) in points.iter().enumerate() {
        let b = points[(i + 1) % points.len()];
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    inside
}

impl Edges {
    /// The closed line through `points`.
    pub(super) fn of(points: Vec<Vec2>) -> Self {
        let empty = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        let (lo, hi) = (points.iter()).fold(empty, |(lo, hi), p| (lo.min(*p), hi.max(*p)));
        let room = (hi - lo).max_element().max(1e-6) * 0.02;
        let (lo, hi) = (lo - room, hi + room);
        let square = (hi - lo) / ACROSS as f32;
        // From a square's middle to its corner.
        let corner = square.length() * 0.5;
        let mut squares = Vec::with_capacity(ACROSS * ACROSS);
        let mut near = Vec::new();
        let mut far: Vec<f32> = Vec::with_capacity(points.len());
        for y in 0..ACROSS {
            for x in 0..ACROSS {
                let middle = lo + square * (Vec2::new(x as f32, y as f32) + 0.5);
                // The nearest to any place of the square is no further from
                // its middle than the nearest there and twice the way to a
                // corner.
                far.clear();
                far.extend((0..points.len()).map(|i| {
                    let b = points[(i + 1) % points.len()];
                    from_piece(middle, points[i], b).0.sqrt()
                }));
                let nearest = far.iter().copied().fold(f32::INFINITY, f32::min);
                let within = nearest + corner * 2.0 * 1.001;
                let from = near.len() as u32;
                near.extend(
                    (0u32..)
                        .zip(&far)
                        .filter(|(_, d)| **d <= within)
                        .map(|(i, _)| i),
                );
                squares.push(Square {
                    from,
                    to: near.len() as u32,
                    inside: is_inside(&points, middle),
                });
            }
        }
        Self {
            points,
            lo,
            square,
            squares,
            near,
        }
    }

    /// How far `p` is outside the line (inside: less than 0), and which way
    /// leads out there.
    pub(super) fn distance(&self, p: Vec2) -> (f32, Vec2) {
        let at = (p - self.lo) / self.square;
        let last = ACROSS as f32 - 1.0;
        let held = at.floor().clamp(Vec2::ZERO, Vec2::splat(last));
        let index = held.y as usize * ACROSS + held.x as usize;
        let Some(square) = self.squares.get(index) else {
            return (f32::INFINITY, Vec2::X);
        };
        let middle = self.lo + self.square * (held + 0.5);
        let near = &self.near[square.from as usize..square.to as usize];
        let mut inside = square.inside;
        let mut best = (f32::INFINITY, Vec2::X);
        for &i in near {
            let i = i as usize;
            let (a, b) = (self.points[i], self.points[(i + 1) % self.points.len()]);
            let from = from_piece(p, a, b);
            if from.0 < best.0 {
                best = from;
            }
            if crosses((middle, p), a, b) {
                inside = !inside;
            }
        }
        // (Off the grid: outside, whatever it crossed on the way.)
        if at.min_element() < 0.0 || at.max_element() > ACROSS as f32 {
            inside = false;
        }
        let far = best.0.sqrt();
        let out = best.1.normalize_or(Vec2::X);
        if inside { (-far, -out) } else { (far, out) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The distance asked of every piece.
    fn plainly(points: &[Vec2], p: Vec2) -> f32 {
        let far = (0..points.len())
            .map(|i| from_piece(p, points[i], points[(i + 1) % points.len()]).0)
            .fold(f32::INFINITY, f32::min)
            .sqrt();
        if is_inside(points, p) { -far } else { far }
    }

    #[test]
    fn the_grid_tells_what_asking_every_piece_does() {
        // A star, a wobbly ring that crosses itself, and a thin spike.
        let star = (0..10).map(|i| {
            let r = if i % 2 == 0 { 50.0 } else { 18.0 };
            Vec2::from_angle(i as f32 * 0.628_318_5) * r
        });
        let wobbly = (0..300).map(|i| {
            let a = i as f32 * 0.043;
            Vec2::from_angle(a) * (40.0 + 12.0 * (a * 5.3).sin())
        });
        let spike = [(0.0, 0.0), (90.0, 1.0), (0.0, 2.0)].map(|(x, y)| Vec2::new(x, y));
        for points in [star.collect(), wobbly.collect(), spike.to_vec()] {
            let points: Vec<Vec2> = points;
            let edges = Edges::of(points.clone());
            let mut inside = 0;
            for i in 0..4000 {
                // Scattered evenly over and past it.
                let f = |k: f32| ((i as f32 * k).fract() - 0.5) * 130.0;
                let p = Vec2::new(f(0.618_034), f(0.414_213_6));
                let (far, out) = edges.distance(p);
                let plain = plainly(&points, p);
                let on_grid = p.cmpge(edges.lo).all()
                    && p.cmple(edges.lo + edges.square * ACROSS as f32).all();
                assert!(
                    far.signum() == plain.signum() || plain.abs() < 1e-3,
                    "{p}: {far} {plain}"
                );
                if on_grid {
                    assert!((far - plain).abs() < 1e-3, "{p}: {far} {plain}");
                }
                assert!((out.length() - 1.0).abs() < 1e-3);
                inside += usize::from(far < 0.0);
            }
            assert!(inside > 5);
        }
    }

    #[test]
    fn what_a_line_goes_round_twice_is_left_out() {
        // A five-pointed star drawn in one go.
        let points: Vec<Vec2> = (0..5)
            .map(|i| Vec2::from_angle(i as f32 * 2.0 * std::f32::consts::TAU / 5.0) * 10.0)
            .collect();
        let edges = Edges::of(points);
        assert!(edges.distance(Vec2::ZERO).0 > 0.0, "its middle");
        assert!(edges.distance(Vec2::X * 7.0).0 < 0.0, "a point of it");
    }
}
