//! Where a dab's edge lies on the surface, for the brush's cursor
//! ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)):
//! worked out from the same laying as the paint, so the ring shows what
//! will be painted, on turned and curved surfaces too.

use super::along::Lay;
use super::ready::{Ready, With, ready};
use super::{DabJob, Frame, Piece, offset_in};
use crate::form::Rim;
use crate::surface::barycentric;
use crate::tip_picture::TipPicture;
use crate::wrap::Unfolder;
use glam::{Vec2, Vec3};

/// A dab's edge and the edge of its hard part, as lines on the surface in
/// the world. A line that closes ends where it began.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    /// Where the paint ends.
    pub edge: Vec<Vec<Vec3>>,
    /// Where it stops being at full strength.
    pub core: Vec<Vec<Vec3>>,
}

/// How many straight lines make a whole circle.
const LINES: usize = 72;

/// Triangles shorter than this share of the radius take one straight
/// piece of the edge each; longer ones the circle itself.
const SHORT: f32 = 0.25;

/// Ends of lines this close, as a share of the radius, are the same place:
/// on a curved shape two triangles beside each other put the edge a hair
/// apart where it runs almost along the side they share.
const NEAR: f32 = 0.06;

/// Lines shorter than this share of the radius are left out when there are
/// others: scraps where two ways to a place are as long.
const SCRAP: f32 = 0.15;

/// A circle on a piece: the piece's corners laid flat, where its middle
/// is among them and its radius.
struct Ring {
    corners: [Vec2; 3],
    middle: Vec2,
    radius: f32,
    /// Which of the piece's ways it belongs to.
    way: usize,
}

impl Outline {
    /// The outline of `job`'s dab on a texture `size` texels across. Only
    /// the parts the camera sees, unless `all`.
    /// `picture` is its tip's, if it is one.
    pub fn of(job: &DabJob<'_>, size: u32, all: bool, picture: Option<&TipPicture>) -> Self {
        let mut unfolder = Unfolder::default();
        // The brush itself, not one dab of it.
        let mut whole = *job;
        whole.brush = job.brush.like_itself();
        let job = &whole;
        let ready = ready(job, size as f32, &mut unfolder, With::default());
        let rim = Rim::of(&job.brush, (&ready.tip(1.0), ready.turn), picture);
        let hard = job.brush.hardness.clamp(0.0, 1.0);
        let lines = |level: f32| {
            let mut out = Vec::new();
            for (n, piece) in ready.pieces.iter().enumerate() {
                // A triangle past the texture's edge comes once for each
                // square it reaches.
                if n > 0 && ready.pieces[n - 1].world == piece.world {
                    continue;
                }
                match &rim {
                    None => lines_on(&ready, piece, level, &mut out),
                    Some(rim) => {
                        shaped_lines_on(&ready, piece, (rim, level), WHOLE, 0, &mut out);
                    }
                }
            }
            if !all {
                out.retain(|line| seen(job, line));
            }
            let radius = job.dab.world_radius * level;
            let mut lines = joined(&out, radius * NEAR);
            let long = |line: &Vec<Vec3>| {
                let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
                length > radius * SCRAP
            };
            if lines.iter().any(long) {
                lines.retain(long);
            }
            lines
        };
        Self {
            edge: lines(1.0),
            // (A picture is as strong as it is.)
            core: if (0.05..0.95).contains(&hard) && job.brush.tip != crate::Tip::Picture {
                lines(hard)
            } else {
                Vec::new()
            },
        }
    }
}

/// A whole triangle, by its corners' weights.
const WHOLE: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A triangle under a dab with a shape of its own is looked at in parts
/// this small beside the radius.
const PART: f32 = 0.09;

/// How often a triangle is halved for that, at most.
const HALVED: u32 = 48;

/// The lines of the edge of a dab with a shape of its own on the part of
/// `piece` between `corners`, into `out`: parts the edge can run through are
/// halved until they are small, then it goes straight across them.
fn shaped_lines_on(
    ready: &Ready<'_>,
    piece: &Piece,
    (rim, level): (&Rim<'_>, f32),
    corners: [[f32; 3]; 3],
    halved: u32,
    out: &mut Vec<[Vec3; 2]>,
) {
    let [a, b, c] = piece.world;
    let place = |w: [f32; 3]| a * w[0] + b * w[1] + c * w[2];
    let between = |p: [f32; 3], q: [f32; 3], t: f32| [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
    let at = corners.map(place);
    let radius = ready.job.dab.world_radius.max(1e-9);
    let sides = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| at[i].distance(at[j]) / radius);
    let longest = sides.iter().copied().fold(0.0, f32::max);
    let off = |w: [f32; 3]| rim.outside(offset(ready, piece, w).0, level);
    if longest > PART && halved < HALVED {
        let middle = [0, 1, 2].map(|k| (corners[0][k] + corners[1][k] + corners[2][k]) / 3.0);
        if off(middle).abs() > longest * 2.0 {
            return;
        }
        // Halved across its longest side.
        let k = (0..3).find(|k| sides[*k] == longest).unwrap_or(0);
        let (p, q, r) = (corners[k], corners[(k + 1) % 3], corners[(k + 2) % 3]);
        let half = between(p, q, 0.5);
        for part in [[p, half, r], [half, q, r]] {
            shaped_lines_on(ready, piece, (rim, level), part, halved + 1, out);
        }
        return;
    }
    let offs = corners.map(off);
    let mut ends = Vec::new();
    for k in 0..3 {
        let next = (k + 1) % 3;
        if (offs[k] < 0.0) != (offs[next] < 0.0) {
            let t = offs[k] / (offs[k] - offs[next]);
            ends.push(between(corners[k], corners[next], t));
        }
    }
    if let [p, q] = ends[..]
        && offset(ready, piece, between(p, q, 0.5)).1 >= 0.5
    {
        out.push([place(p), place(q)]);
    }
}

/// How far a place of a piece is from the dab's middle, as a share of its
/// radius, and how much of the paint stays there.
fn share(ready: &Ready<'_>, piece: &Piece, weights: [f32; 3]) -> (f32, f32) {
    let (offset, kept) = offset(ready, piece, weights);
    (offset.length(), kept)
}

/// The same, with which way it lies.
fn offset(ready: &Ready<'_>, piece: &Piece, weights: [f32; 3]) -> (Vec2, f32) {
    let dab = &ready.job.dab;
    let [a, b, c] = piece.world;
    let at = a * weights[0] + b * weights[1] + c * weights[2];
    if let Some(Lay { ways, .. }) = piece.lay {
        let ways = &ready.ways[ways.0 as usize..(ways.0 + ways.1) as usize];
        let offset = super::offset_along(ways, weights);
        return (offset / dab.world_radius.max(1e-9), 1.0);
    }
    let texel =
        piece.texel[0] * weights[0] + piece.texel[1] * weights[1] + piece.texel[2] * weights[2];
    let screen = ready
        .job
        .target
        .view
        .screen(at)
        .map_or(Vec2::INFINITY, |s| s.0);
    let (offset, radius, kept) = offset_in(&ready.frame, texel, (at, piece.normal), screen, dab);
    (offset / radius.max(1e-9), kept)
}

/// The circles a dab's edge at `level` of its radius follows on `piece`.
fn rings(ready: &Ready<'_>, piece: &Piece, level: f32) -> Vec<Ring> {
    let radius = ready.job.dab.world_radius * level;
    if let Some(Lay { ways, .. }) = piece.lay {
        let ways = &ready.ways[ways.0 as usize..(ways.0 + ways.1) as usize];
        return ways
            .iter()
            .enumerate()
            .flat_map(|(way, laid)| {
                laid.starts().map(move |(middle, before)| Ring {
                    way,
                    corners: laid.corners,
                    middle,
                    radius: radius - before,
                })
            })
            .collect();
    }
    match ready.frame {
        Frame::Uv { centre, radius } => vec![Ring {
            corners: piece.texel,
            middle: centre,
            radius: radius * level,
            way: 0,
        }],
        Frame::Surface {
            centre,
            across,
            down,
            wrap: false,
            ..
        } => vec![Ring {
            corners: piece.world.map(|p| {
                let d = p - centre;
                Vec2::new(d.dot(across), d.dot(down))
            }),
            middle: Vec2::ZERO,
            radius,
            way: 0,
        }],
        // Straight through space: a ball cut by the triangle's plane.
        Frame::Surface { centre, .. } => {
            let across = piece.normal.any_orthonormal_vector();
            let down = piece.normal.cross(across);
            let off = (centre - piece.world[0]).dot(piece.normal);
            vec![Ring {
                corners: piece.world.map(|p| {
                    let d = p - centre;
                    Vec2::new(d.dot(across), d.dot(down))
                }),
                middle: Vec2::ZERO,
                radius: (radius * radius - off * off).max(0.0).sqrt(),
                way: 0,
            }]
        }
        // Round on screen: the cursor draws that itself.
        Frame::Camera | Frame::Along => Vec::new(),
    }
}

/// The lines of the edge at `level` on `piece`, into `out`.
fn lines_on(ready: &Ready<'_>, piece: &Piece, level: f32, out: &mut Vec<[Vec3; 2]>) {
    let [a, b, c] = piece.world;
    let place = |w: [f32; 3]| a * w[0] + b * w[1] + c * w[2];
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let mut keep = |ends: [[f32; 3]; 2]| {
        let middle = [0, 1, 2].map(|k| (ends[0][k] + ends[1][k]) * 0.5);
        if share(ready, piece, middle).1 >= 0.5 {
            out.push(ends.map(place));
        }
    };
    if longest < ready.job.dab.world_radius * level * SHORT {
        // Between corners inside and outside it, straight across.
        let corners = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let off = corners.map(|w| share(ready, piece, w).0 - level);
        let mut ends = Vec::new();
        for k in 0..3 {
            let next = (k + 1) % 3;
            if (off[k] < 0.0) != (off[next] < 0.0) {
                let t = off[k] / (off[k] - off[next]);
                ends.push(
                    [0, 1, 2]
                        .map(|i: usize| corners[k][i] + (corners[next][i] - corners[k][i]) * t),
                );
            }
        }
        if let [p, q] = ends[..] {
            keep([p, q]);
        }
        return;
    }
    for ring in rings(ready, piece, level) {
        if ring.radius.is_nan() || ring.radius <= 0.0 {
            continue;
        }
        let at = |n: usize| {
            let angle = std::f32::consts::TAU * (n % LINES) as f32 / LINES as f32;
            barycentric(
                ring.middle + Vec2::from_angle(angle) * ring.radius,
                ring.corners,
            )
        };
        for n in 0..LINES {
            let (Some(p), Some(q)) = (at(n), at(n + 1)) else {
                break;
            };
            let Some(ends) = inside_of([p, q]) else {
                continue;
            };
            let middle = [0, 1, 2].map(|k| (ends[0][k] + ends[1][k]) * 0.5);
            if is_shortest(ready, piece, &ring, middle) {
                keep(ends);
            }
        }
    }
}

/// Whether the way `ring` belongs to, starting where it does, is the
/// shortest to the place at `weights` on `piece`: where another is, the
/// place is inside the dab. Of two as short, the first.
fn is_shortest(ready: &Ready<'_>, piece: &Piece, ring: &Ring, weights: [f32; 3]) -> bool {
    let Some(Lay { ways, .. }) = piece.lay else {
        return true;
    };
    let ways = &ready.ways[ways.0 as usize..(ways.0 + ways.1) as usize];
    let mine = &ways[ring.way];
    let place = mine.at(weights);
    let little = ready.job.dab.world_radius * 1e-3;
    let distance = mine.distance(place);
    let from_here = mine
        .starts()
        .find(|(middle, _)| *middle == ring.middle)
        .map_or(f32::INFINITY, |(middle, before)| {
            before + middle.distance(place)
        });
    (from_here - distance).abs() <= little
        && ways.iter().enumerate().all(|(n, other)| {
            let theirs = other.distance(other.at(weights));
            n == ring.way
                || theirs > distance + little
                || (theirs > distance - little && n > ring.way)
        })
}

/// The part of the line between two places (in a triangle's weights)
/// inside the triangle.
fn inside_of([p, q]: [[f32; 3]; 2]) -> Option<[[f32; 3]; 2]> {
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let (a, b) = (p[k], q[k]);
        if a < 0.0 && b < 0.0 {
            return None;
        }
        if a < 0.0 {
            from = from.max(a / (a - b));
        } else if b < 0.0 {
            to = to.min(a / (a - b));
        }
    }
    let at = |t: f32| [0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * t);
    (from < to).then(|| [at(from), at(to)])
}

/// Whether the camera sees the middle of `line`, lying on `job`'s shape.
fn seen(job: &DabJob<'_>, line: &[Vec3; 2]) -> bool {
    if job.brush.paints_through() {
        return true;
    }
    let target = &job.target;
    let middle = (line[0] + line[1]) * 0.5;
    let inverse = target.model.inverse();
    let toward = target.view.toward_camera(middle);
    // From a little off the surface, or the ray would meet it at once.
    let lift = toward
        * job
            .dab
            .world_radius
            .min(job.dab.world.distance(target.view.eye))
        * 0.02;
    let origin = inverse.transform_point3(middle + lift);
    let way = inverse.transform_vector3(toward);
    match target.surface.hit(origin, way) {
        None => true,
        Some((far, _)) => !target.view.flat && far >= (target.view.eye - middle).length(),
    }
}

/// `lines` joined end to end where they meet, give or take `near`.
fn joined(lines: &[[Vec3; 2]], near: f32) -> Vec<Vec<Vec3>> {
    let near = near.max(1e-6);
    let cell = |p: Vec3| (p / (near * 4.0)).floor().as_ivec3();
    let mut ends: std::collections::HashMap<glam::IVec3, Vec<(usize, usize)>> =
        std::collections::HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        for (e, p) in line.iter().enumerate() {
            ends.entry(cell(*p)).or_default().push((i, e));
        }
    }
    let mut used = vec![false; lines.len()];
    // The line not yet used that starts nearest `p`, turned to start there.
    let next = |p: Vec3, used: &[bool]| {
        let mut best: Option<(f32, usize, usize)> = None;
        let (lo, hi) = (cell(p - Vec3::splat(near)), cell(p + Vec3::splat(near)));
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    for &(i, e) in ends.get(&glam::IVec3::new(x, y, z)).into_iter().flatten() {
                        let gap = lines[i][e].distance(p);
                        if !used[i] && gap <= near && best.is_none_or(|b| gap < b.0) {
                            best = Some((gap, i, e));
                        }
                    }
                }
            }
        }
        best.map(|(_, i, e)| (i, lines[i][1 - e]))
    };
    let mut out = Vec::new();
    for i in 0..lines.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        // Both ways from here.
        let mut path = std::collections::VecDeque::from(lines[i]);
        while let Some((i, p)) = path.back().and_then(|p| next(*p, &used)) {
            used[i] = true;
            path.push_back(p);
        }
        while let Some((i, p)) = path.front().and_then(|p| next(*p, &used)) {
            used[i] = true;
            path.push_front(p);
        }
        // Closed, if its ends meet.
        if path.len() > 3
            && let (Some(a), Some(b)) = (path.front().copied(), path.back().copied())
            && a.distance(b) <= near
        {
            path.push_back(a);
        }
        out.push(path.into());
    }
    out
}

#[cfg(test)]
mod tests;
