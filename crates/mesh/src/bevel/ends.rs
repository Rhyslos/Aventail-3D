//! Where one bevelled edge ends on a flat side that plain edges run across
//! ([decision 0360](../../../../docs/decisions/0360-bevels-end-cleanly.md)).

use super::{Wedge, profile_point, towards};
use crate::{Mesh, VertexId};
use glam::Vec3;

/// Two plain polygons at a bevel's end count as one flat side when their
/// facings are at most this far apart (the cosine of 25°). Over a sharper
/// bend the point is a corner of the shape that has to stay.
const FLAT: f32 = 0.906;

/// The side a lone bevelled edge ends on: the plain polygons round the
/// point, in order from one side of the strip to the other, and how far
/// round each plain edge between two of them lies.
pub(super) struct End {
    /// The first of the wedges beside the strip, then the plain ones; the
    /// other wedge beside the strip is the last.
    pub(super) wedges: Vec<usize>,
    /// The plain edges between two plain wedges: the point at the far end,
    /// and how far round it lies from the strip's first side (0) to its
    /// last (1).
    pub(super) across: Vec<(VertexId, f32)>,
}

impl End {
    /// Which of a strip's `segments` + 1 end points each plain edge in
    /// [`Self::across`] goes to: the nearest round, never past the next.
    pub(super) fn rows(&self, segments: u32) -> Vec<usize> {
        self.across
            .iter()
            .map(|(_, share)| (share * segments as f32).round() as usize)
            .collect()
    }
}

/// The flat side a bevel ends on at `v`: when only one of the edges there
/// is bevelled, two or more plain polygons lie on its other side and those
/// lie flat. `None` otherwise; a single plain polygon already takes the
/// strip's end whole.
pub(super) fn flat_end(
    original: &Mesh,
    v: VertexId,
    wedges: &[Wedge],
    bevelled: &impl Fn(VertexId, VertexId) -> bool,
    segments: u32,
) -> Option<End> {
    let n = wedges.len();
    let mut strips = (0..n).filter(|i| bevelled(wedges[*i].before, v));
    let first = strips.next()?;
    if strips.next().is_some() || n < 4 {
        return None;
    }
    let order: Vec<usize> = (0..n).map(|i| (first + i) % n).collect();
    let plain = &order[1..n - 1];
    let normals: Vec<Vec3> = plain
        .iter()
        .map(|i| original.face_normal(wedges[*i].face))
        .collect();
    let mean = normals.iter().copied().sum::<Vec3>().normalize_or_zero();
    if mean == Vec3::ZERO || normals.iter().any(|n| n.dot(mean) < FLAT) {
        return None;
    }
    // How far round each plain polygon reaches at the point.
    let mut sum = 0.0;
    let mut turned = Vec::new();
    for i in plain {
        let w = &wedges[*i];
        let a = towards(original, v, w.before);
        let b = towards(original, v, w.after);
        // Clockwise as the polygon runs, so a corner bent inwards counts
        // as the wide angle it is.
        let angle = b.cross(a).dot(mean).atan2(a.dot(b));
        sum += if angle < 0.0 {
            angle + std::f32::consts::TAU
        } else {
            angle
        };
        turned.push((w.after, sum));
    }
    turned.pop();
    if !(sum.is_finite() && sum > 1e-4) {
        return None;
    }
    let across: Vec<(VertexId, f32)> = turned
        .into_iter()
        .map(|(far, at)| (far, (at / sum).clamp(0.0, 1.0)))
        .collect();
    // Running straight on through the point with no end point in the
    // middle, the strip's end already passes the point itself: moving a
    // plain edge off it would only bend the edge.
    let straight = (sum - std::f32::consts::PI).abs() < 0.02;
    if straight && segments % 2 == 1 {
        return None;
    }
    Some(End {
        wedges: order,
        across,
    })
}

/// How far the strip's end reaches along each plain edge that will end on
/// it, for a bevel sliding `first` and `last` along the edges beside the
/// strip: a wide bevel must not cut past an edge's far end.
pub(super) fn reach(
    original: &Mesh,
    v: VertexId,
    wedges: &[Wedge],
    end: &End,
    (first, last): (f32, f32),
    segments: u32,
    profile: f32,
) -> Vec<(VertexId, f32)> {
    let ends = (
        &wedges[end.wedges[0]],
        &wedges[end.wedges[end.wedges.len() - 1]],
    );
    let a = towards(original, v, ends.0.after) * first;
    let b = towards(original, v, ends.1.before) * last;
    end.rows(segments)
        .into_iter()
        .zip(&end.across)
        .map(|(row, (far, _))| {
            let t = row as f32 / segments as f32;
            let along = profile_point(a, b, Vec3::ZERO, profile, t).dot(towards(original, v, *far));
            (*far, along.max(0.0))
        })
        .collect()
}
