//! Laying a dab along the surface
//! ([decision 0333](../../../docs/decisions/0333-even-strokes.md)).
//!
//! From the triangle under the dab's middle the surface is laid out flat,
//! triangle after triangle across the edges they share, as paper folded
//! round the shape is laid out again. Every place then has its offset
//! from the middle **along the surface**: a dab keeps its size and shape
//! whichever way the surface turns, bends evenly round edges and inside
//! corners, and reaches only what the surface leads to, so nothing comes
//! through a thin wall or jumps to a part that happens to be near.
//!
//! A triangle can be reached more than one way (round either side of a
//! box's corner): it is then laid out once for each, and each place takes
//! the shortest. Where the surface spans more than a full turn round a
//! corner, or at the rim of an open shape, the shortest way bends at that
//! corner, and the distance goes round it.

use crate::folds::{Fold, Folds, Over};
use crate::surface::{PaintSurface, closest_on_triangle};
use glam::{Mat4, Vec2, Vec3};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// The most ways one triangle is laid out.
const MOST_WAYS: usize = 4;

/// A way to a triangle is only kept if it makes some place of it nearer
/// by this share of the dab's reach.
const WORTH: f32 = 2e-3;

/// Triangles longer than this share of the reach may have places near the
/// middle that only another way there gets right: every way is kept.
const LONG: f32 = 0.5;

/// One triangle laid out flat, one way there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Laid {
    /// Which triangle.
    pub(crate) triangle: u32,
    /// Its corners, across and down from the dab's middle.
    pub(crate) corners: [Vec2; 3],
    /// Where the last stretch of the way there starts: the middle, or the
    /// corner the way last bent at.
    from: Vec2,
    /// How long the way to `from` is.
    before: f32,
    /// The edge it was reached across (from this corner to the next), and
    /// whether the way bends at its ends; none for the first triangle.
    entry: Option<(u8, [bool; 2])>,
    /// Whether every place in it is reached without a bend: quicker.
    direct: bool,
    /// The next way the same triangle was reached (its place in the list,
    /// plus one; 0 for none).
    next: u32,
}

/// Which side of the line from `a` to `b` the place `p` is on, and how far
/// (twice the area between them).
fn side(a: Vec2, b: Vec2, p: Vec2) -> f32 {
    (b - a).perp_dot(p - a)
}

impl Laid {
    /// Where the way to `p` bends just before it: the corner, or none if
    /// it goes straight.
    fn bend_to(&self, p: Vec2) -> Option<Vec2> {
        let (edge, bends) = self.entry?;
        let edge = usize::from(edge);
        let (a, b) = (self.corners[edge], self.corners[(edge + 1) % 3]);
        let open = side(self.from, a, b);
        // Seen along the edge itself there is no between to be outside of.
        if open.abs() <= 1e-12 {
            return None;
        }
        if bends[0] && side(self.from, a, p) * open < 0.0 {
            return Some(a);
        }
        if bends[1] && side(self.from, b, p) * open > 0.0 {
            return Some(b);
        }
        None
    }

    /// Whether every place in it is reached straight from the dab's middle.
    pub(crate) fn is_straight(&self) -> bool {
        self.direct && self.before == 0.0
    }

    /// Whether every place in it is reached without a bend.
    pub(crate) fn is_direct(&self) -> bool {
        self.direct
    }

    /// How far `p` (laid out as this triangle is) lies from the dab's
    /// middle, along the surface.
    #[inline]
    pub(crate) fn distance(&self, p: Vec2) -> f32 {
        if self.direct {
            return self.before + p.distance(self.from);
        }
        match self.bend_to(p) {
            Some(corner) => self.before + corner.distance(self.from) + p.distance(corner),
            None => self.before + p.distance(self.from),
        }
    }

    /// Where the last stretch of a way to this triangle can start, and how
    /// long the way there is: for a dab's outline.
    pub(crate) fn starts(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        let corners = self.entry.into_iter().flat_map(|(edge, bends)| {
            let edge = usize::from(edge);
            [edge, (edge + 1) % 3]
                .into_iter()
                .zip(bends)
                .filter(|(_, bends)| *bends)
                .map(|(k, _)| self.corners[k])
        });
        std::iter::once((self.from, self.before)).chain(
            corners
                .filter(|_| !self.direct)
                .map(|c| (c, self.before + c.distance(self.from))),
        )
    }

    /// The offset of `p` from the middle: the way there, as long as the
    /// distance along the surface.
    #[inline]
    pub(crate) fn offset(&self, p: Vec2) -> Vec2 {
        if self.direct && self.before == 0.0 {
            return p;
        }
        p.normalize_or_zero() * self.distance(p)
    }

    /// Its place at weights `w`.
    #[inline]
    pub(crate) fn at(&self, w: [f32; 3]) -> Vec2 {
        self.corners[0] * w[0] + self.corners[1] * w[1] + self.corners[2] * w[2]
    }
}

/// Where a dab lands: its middle, and which way is across and down in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Landing {
    /// The triangle its middle lies on.
    pub(crate) triangle: usize,
    /// Its middle, in the world.
    pub(crate) centre: Vec3,
    /// Across, on the triangle (unit length).
    pub(crate) across: Vec3,
    /// Down, on the triangle, square to it.
    pub(crate) down: Vec3,
}

/// The triangle of `surface` (placed by `model`) nearest `at` (in the
/// world), and `at` on its flat. That lies beside the triangle for a dab
/// whose middle is off the shape's edge ([`beside`]). Of two as near, the
/// one whose own flat `at` lies in, then the one facing `toward`.
pub(crate) fn land(
    surface: &PaintSurface,
    model: Mat4,
    at: Vec3,
    reach: f32,
    toward: Vec3,
) -> Option<(usize, Vec3)> {
    let inverse = model.inverse();
    let scale = largest_scale(model);
    let local = inverse.transform_point3(at);
    if !local.is_finite() || !reach.is_finite() {
        return None;
    }
    let little = reach * 1e-3;
    let mut near = Vec::new();
    for share in [0.01, 0.2, 1.05] {
        surface.near(local, reach * share / scale, &mut near);
        let mut best: Option<([f32; 3], usize, Vec3)> = None;
        for &i in &near {
            let world = surface.triangles()[i]
                .points
                .map(|p| model.transform_point3(p));
            let (place, _) = closest_on_triangle(at, &world);
            let gap = place.distance(at);
            let normal = facing_of(&world, model);
            if !gap.is_finite() || gap > reach * share || normal == Vec3::ZERO {
                continue;
            }
            let off = (at - world[0]).dot(normal);
            let marks = [gap, off.abs(), -normal.dot(toward)];
            let better = best.is_none_or(|(b, ..)| {
                (0..3)
                    .find(|k| (marks[*k] - b[*k]).abs() > little.min(1e-3 + marks[*k] * 1e-3))
                    .is_some_and(|k| marks[k] < b[k])
            });
            if better {
                best = Some((marks, i, at - normal * off));
            }
        }
        if let Some((_, i, place)) = best {
            return Some((i, place));
        }
    }
    None
}

/// How far a dab's middle beside the shape moves out, at most, for each
/// unit it moves on screen: where the surface at the edge is seen almost
/// edge-on, its flat would run away from the camera for ever.
const MOST_OUT: f32 = 3.0;

/// Where the middle of a dab belongs when the pointer is just off the
/// shape ([decision 0333](../../../docs/decisions/0333-even-strokes.md)),
/// so that the brush's rim still paints it: on the flat of the surface
/// nearest the pointer, carried on past its edge. `ray` is the ray through
/// the pointer (its start and its unit direction), `edge` the place on the
/// shape's edge nearest it on screen, facing `normal`, where a screen
/// point spans `per_point` and the pointer is `points` away.
pub fn beside(
    (origin, way): (Vec3, Vec3),
    (edge, normal): (Vec3, Vec3),
    points: f32,
    per_point: f32,
) -> Vec3 {
    let most = points * per_point * MOST_OUT;
    // The pointer as deep as the edge: which way out it lies.
    let level = origin + way * (edge - origin).dot(way);
    let flat = |v: Vec3| v - normal * v.dot(normal);
    let down = way.dot(normal);
    if down.abs() > 1e-4 {
        let place = origin + way * ((edge - origin).dot(normal) / down);
        if place.distance(edge) <= most {
            return place;
        }
    }
    edge + flat(level - edge).normalize_or_zero() * most
}

/// The most triangles a dab is moved over: a shape with ever smaller ones
/// round a corner mustn't hold it for ever.
const MOST_CROSSED: usize = 4096;

/// Where one ends up going straight on along `surface` (placed by `model`)
/// from `landing`, by `by` across and down from it, over every edge as over
/// a fold in paper; and which way `landing`'s across lies there. Past the
/// rim of an open shape it goes on along the flat there.
pub(crate) fn walk(
    surface: &PaintSurface,
    model: Mat4,
    landing: &Landing,
    by: Vec2,
) -> (Vec3, Vec3) {
    let (mut at, mut across) = (landing.centre, landing.across);
    let way = landing.across * by.x + landing.down * by.y;
    let mut left = way.length();
    let Some(mut way) = way.try_normalize() else {
        return (at, across);
    };
    let links = surface.links();
    let mut triangle = landing.triangle;
    let mut entry = None;
    for _ in 0..MOST_CROSSED {
        let world = surface.triangles()[triangle]
            .points
            .map(|p| model.transform_point3(p));
        let normal = (world[1] - world[0])
            .cross(world[2] - world[0])
            .normalize_or_zero();
        // The edge the way leaves by: the first it meets from inside.
        let leaves = (0..3)
            .filter(|k| Some(*k) != entry)
            .filter_map(|k| {
                let edge = (world[(k + 1) % 3] - world[k]).try_normalize()?;
                let out = edge.cross(normal);
                let fast = way.dot(out);
                (fast > 1e-7).then(|| (((world[k] - at).dot(out) / fast).max(0.0), k, edge, out))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, k, edge, out)) = leaves.filter(|l| l.0 < left) else {
            break;
        };
        let Some((beside, there)) = links.beside(triangle, k).next() else {
            // The rim of an open shape.
            break;
        };
        let other = surface.triangles()[beside]
            .points
            .map(|p| model.transform_point3(p));
        // Into the next, square to the edge between them.
        let to = other[(there + 2) % 3] - other[there];
        let Some(into) = (to - edge * to.dot(edge)).try_normalize() else {
            break;
        };
        at += way * far;
        left -= far;
        let over = |v: Vec3| edge * v.dot(edge) + into * v.dot(out);
        way = over(way).normalize_or(way);
        across = over(across).normalize_or(across);
        (triangle, entry) = (beside, Some(there));
    }
    (at + way * left, across)
}

/// How much `model` enlarges at most.
pub(crate) fn largest_scale(model: Mat4) -> f32 {
    model
        .to_scale_rotation_translation()
        .0
        .abs()
        .max_element()
        .max(1e-6)
}

/// Which way a triangle at `world` faces when its shape is placed by
/// `model`.
pub(crate) fn facing_of(world: &[Vec3; 3], model: Mat4) -> Vec3 {
    let n = (world[1] - world[0])
        .cross(world[2] - world[0])
        .normalize_or_zero();
    if model.determinant() < 0.0 { -n } else { n }
}

/// A way across an edge still to be followed, the nearest first.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ahead {
    /// The least distance of any place on the edge.
    distance: f32,
    /// The triangle it leads out of (its place in the list).
    out_of: u32,
}

impl Eq for Ahead {}
impl Ord for Ahead {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .distance
            .total_cmp(&self.distance)
            .then(other.out_of.cmp(&self.out_of))
    }
}
impl PartialOrd for Ahead {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Lays out one dab's surface after another, keeping its lists.
#[derive(Debug, Default)]
pub(crate) struct Unfolder {
    /// For each triangle of the shape, the first way it was reached (its
    /// place in `laid` plus one; 0 for none).
    first: Vec<u32>,
    laid: Vec<Laid>,
    ahead: BinaryHeap<Ahead>,
}

impl Unfolder {
    /// Every triangle of `surface` (placed by `model`) with a place within
    /// `reach` of `landing` along the surface, laid out, each way there.
    pub(crate) fn unfold(
        &mut self,
        surface: &PaintSurface,
        model: Mat4,
        landing: &Landing,
        reach: f32,
    ) -> &[Laid] {
        for laid in self.laid.drain(..) {
            if let Some(first) = self.first.get_mut(laid.triangle as usize) {
                *first = 0;
            }
        }
        self.ahead.clear();
        let triangles = surface.triangles();
        if landing.triangle >= triangles.len() || !reach.is_finite() {
            return &self.laid;
        }
        if self.first.len() != triangles.len() {
            self.first = vec![0; triangles.len()];
        }
        let links = surface.links();
        let folds = surface.folds(model);
        // From beside the shape, triangles are seen past the first one's
        // edges too, from outside.
        let outside = {
            let w = triangles[landing.triangle]
                .points
                .map(|p| model.transform_point3(p));
            let (on, _) = closest_on_triangle(landing.centre, &w);
            on.distance(landing.centre) > reach * 0.01
        };
        let place = |i: usize| triangles[i].points.map(|p| model.transform_point3(p));
        let corners = place(landing.triangle).map(|p| {
            let d = p - landing.centre;
            Vec2::new(d.dot(landing.across), d.dot(landing.down))
        });
        self.keep(Laid {
            triangle: landing.triangle as u32,
            corners,
            from: Vec2::ZERO,
            before: 0.0,
            entry: None,
            direct: true,
            next: 0,
        });
        while let Some(Ahead { out_of, .. }) = self.ahead.pop() {
            let here = self.laid[out_of as usize];
            let triangle = here.triangle as usize;
            for k in 0..3 {
                if here.entry.is_some_and(|(e, _)| usize::from(e) == k) {
                    continue;
                }
                let (a, b) = (here.corners[k], here.corners[(k + 1) % 3]);
                let inside = side(a, b, here.corners[(k + 2) % 3]);
                let length = a.distance(b);
                if inside == 0.0 || length <= 0.0 {
                    continue;
                }
                // The way on to this edge: straight, or round the corner
                // it has to go past.
                let (from, before) = match here.bend_to((a + b) * 0.5) {
                    Some(corner) => (corner, here.before + corner.distance(here.from)),
                    None => (here.from, here.before),
                };
                // An edge seen from behind is nearer by another way.
                let loose = outside && before == 0.0;
                if !loose && side(a, b, from) * inside.signum() < -1e-4 * length * reach {
                    continue;
                }
                let nearest = before + from.distance(nearest_on(a, b, from));
                if nearest > reach {
                    continue;
                }
                let mut go = |fold: Fold| {
                    let (beside, edge) = (fold.beside, fold.edge);
                    let (p, q) = if fold.turned { (b, a) } else { (a, b) };
                    let way = (q - p) / length;
                    // Away from this triangle, on the edge's other side.
                    let out = (b - a).perp() / length * -inside.signum();
                    let mut corners = [Vec2::ZERO; 3];
                    corners[edge] = p;
                    corners[(edge + 1) % 3] = q;
                    corners[(edge + 2) % 3] = p + way * fold.run + out * fold.rise;
                    let mut next = Laid {
                        triangle: beside as u32,
                        corners,
                        from,
                        before,
                        entry: Some((edge as u8, fold.bends)),
                        direct: false,
                        next: 0,
                    };
                    next.direct = corners.iter().all(|c| next.bend_to(*c).is_none());
                    if self.worth_keeping(&next, reach) {
                        self.keep(next);
                    }
                };
                match folds.as_ref().map(|folds| folds.over(triangle, k)) {
                    Some(Over::Nothing) => {}
                    Some(Over::One(fold)) => go(fold),
                    None | Some(Over::Several) => {
                        let world = place(triangle);
                        for (beside, edge) in links.beside(triangle, k) {
                            go(Fold::over(
                                links,
                                (&world, k),
                                (beside, edge, &place(beside)),
                            ));
                        }
                    }
                }
            }
        }
        if folds.is_none() && Folds::worth(self.laid.len(), triangles.len()) {
            surface.keep_folds(model);
        }
        &self.laid
    }

    /// Adds `laid` to the list, and what lies beyond it to what's ahead.
    fn keep(&mut self, mut laid: Laid) {
        let at = self.laid.len() as u32;
        let first = &mut self.first[laid.triangle as usize];
        laid.next = *first;
        *first = at + 1;
        // Taken up in the order they are reached, so the shortest way to a
        // triangle comes first.
        let distance = laid.entry.map_or(0.0, |(e, _)| {
            let e = usize::from(e);
            let on = nearest_on(laid.corners[e], laid.corners[(e + 1) % 3], laid.from);
            laid.before + on.distance(laid.from)
        });
        self.laid.push(laid);
        self.ahead.push(Ahead {
            distance,
            out_of: at,
        });
    }

    /// Whether `new` brings any place of its triangle nearer than the ways
    /// already there do.
    fn worth_keeping(&self, new: &Laid, reach: f32) -> bool {
        let mut at = self.first[new.triangle as usize];
        if at == 0 {
            return true;
        }
        let little = reach * WORTH;
        let [a, b, c] = new.corners;
        let longest = a
            .distance_squared(b)
            .max(b.distance_squared(c))
            .max(c.distance_squared(a));
        let long = longest > (reach * LONG).powi(2);
        // Its corners and its middle stand for the whole of a small one.
        const PLACES: [[f32; 3]; 4] = [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
        ];
        let mine = PLACES.map(|w| new.distance(new.at(w)));
        let mut others = [f32::INFINITY; 4];
        let mut ways = 0;
        while at != 0 {
            let other = &self.laid[at as usize - 1];
            // The first triangle is where the dab lies: nothing is nearer.
            if other.entry.is_none() {
                return false;
            }
            if long
                && other.entry == new.entry
                && (other.before - new.before).abs() <= little
                && other
                    .corners
                    .iter()
                    .zip(&new.corners)
                    .all(|(p, q)| p.distance(*q) <= little)
            {
                return false;
            }
            for (least, w) in others.iter_mut().zip(PLACES) {
                *least = least.min(other.distance(other.at(w)));
            }
            ways += 1;
            at = other.next;
        }
        ways < MOST_WAYS && (long || mine.iter().zip(&others).any(|(m, o)| *m < o - little))
    }

    /// The triangle of the `n`th way in the list.
    pub(crate) fn triangle(&self, n: usize) -> usize {
        self.laid.get(n).map_or(usize::MAX, |l| l.triangle as usize)
    }

    /// Whether the `n`th way in the list is the last to its triangle.
    pub(crate) fn is_last(&self, n: usize) -> bool {
        self.first.get(self.triangle(n)) == Some(&(n as u32 + 1))
    }

    /// The ways `triangle` was reached, from the last.
    pub(crate) fn ways_to(&self, triangle: usize) -> impl Iterator<Item = &Laid> {
        let mut at = self.first.get(triangle).copied().unwrap_or(0);
        std::iter::from_fn(move || {
            let laid = self.laid.get((at as usize).checked_sub(1)?)?;
            at = laid.next;
            Some(laid)
        })
    }
}

/// How far the corners of the triangles near `at` (in the world) lie from
/// it along `surface` placed by `model`, for painting corners rather than
/// texels: each triangle with a place within `reach`, and its corners'
/// distances. `toward` is the way to the camera, to tell the two sides of
/// a thin shape apart.
pub fn corners_within(
    surface: &PaintSurface,
    model: Mat4,
    (at, toward): (Vec3, Vec3),
    reach: f32,
) -> Vec<(usize, [f32; 3])> {
    let Some((triangle, centre)) = land(surface, model, at, reach, toward) else {
        return Vec::new();
    };
    let world = surface.triangles()[triangle]
        .points
        .map(|p| model.transform_point3(p));
    let normal = facing_of(&world, model);
    let across = normal.any_orthonormal_vector();
    let landing = Landing {
        triangle,
        centre,
        across,
        down: normal.cross(across),
    };
    let mut unfolder = Unfolder::default();
    unfolder
        .unfold(surface, model, &landing, reach)
        .iter()
        .map(|laid| {
            let distances = laid.corners.map(|c| laid.distance(c));
            (laid.triangle as usize, distances)
        })
        .collect()
}

/// The place on the edge from `a` to `b` nearest `p`.
fn nearest_on(a: Vec2, b: Vec2, p: Vec2) -> Vec2 {
    let way = b - a;
    let t = (p - a).dot(way) / way.length_squared().max(1e-20);
    a + way * t.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
