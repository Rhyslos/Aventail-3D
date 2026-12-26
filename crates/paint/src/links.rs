//! Which triangles of a shape touch along an edge, for going along its
//! surface ([`crate::wrap`], [decision 0333](../../../docs/decisions/0333-even-strokes.md)).
//!
//! Triangles touch where their edges' ends lie at the very same places,
//! whether or not the shape shares the points there: a shape brought in
//! from another program is often split along its UV seams and hard edges,
//! and paint must still cross those. Parts that only lie close to each
//! other don't touch.

use crate::surface::PaintTriangle;
use glam::Vec3;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// No edge: the end of an open shape.
const ALONE: u32 = u32::MAX;

/// How much more than a full turn the surface round a corner must span
/// (in radians) for the shortest way past it to bend at it: less changes
/// a distance by nothing one could see.
const SADDLE: f32 = 0.15;

/// The triangles across each edge of each triangle.
#[derive(Debug, Clone, Default)]
pub(crate) struct Links {
    /// For each triangle's three edges (from corner `k` to the next): the
    /// next edge lying there, as triangle × 4 + edge. The edges at one
    /// place form a ring, so three or more triangles can meet.
    across: Vec<[u32; 3]>,
    /// For each triangle, which of its corners the shortest way along the
    /// surface can bend at (one bit each): on the rim of an open shape, or
    /// where the surface spans more than a full turn, as at the inner
    /// corner of a notch.
    bends: Vec<u8>,
}

/// Mixes the numbers hashed here (places and pairs of points): much
/// quicker than the standard hasher, and nothing here comes from outside.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.write_u64(u64::from(v));
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0.rotate_left(5) ^ v).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
}

type Quick<K, V> = HashMap<K, V, BuildHasherDefault<Mix>>;

impl Links {
    /// The links between `triangles`.
    pub(crate) fn of(triangles: &[PaintTriangle]) -> Self {
        // A number for every different place.
        let mut places: Quick<(u32, u32, u32), u32> = Quick::default();
        places.reserve(triangles.len() / 2 + 3);
        // Adding zero makes minus zero plain zero: the same place.
        let key = |p: Vec3| {
            let p = p + Vec3::ZERO;
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits())
        };
        let points: Vec<[u32; 3]> = triangles
            .iter()
            .map(|t| {
                t.points.map(|p| {
                    let next = places.len() as u32;
                    *places.entry(key(p)).or_insert(next)
                })
            })
            .collect();
        let mut turn = vec![0.0f32; places.len()];
        let mut rim = vec![false; places.len()];
        drop(places);

        let mut across = vec![[ALONE; 3]; triangles.len()];
        let mut first: Quick<(u32, u32), u32> = Quick::default();
        first.reserve(triangles.len() * 3 / 2 + 3);
        for (i, [a, b, c]) in points.iter().enumerate() {
            for (k, (p, q)) in [(a, b), (b, c), (c, a)].into_iter().enumerate() {
                if p == q {
                    // No length: nothing to cross.
                    continue;
                }
                let me = i as u32 * 4 + k as u32;
                match first.entry((*p.min(q), *p.max(q))) {
                    std::collections::hash_map::Entry::Vacant(place) => {
                        place.insert(me);
                        across[i][k] = me;
                    }
                    std::collections::hash_map::Entry::Occupied(place) => {
                        let (t, e) = split(*place.get());
                        across[i][k] = across[t][e];
                        across[t][e] = me;
                    }
                }
            }
        }
        for (i, list) in points.iter().enumerate() {
            for k in 0..3 {
                let (a, b, c) = (list[k], list[(k + 1) % 3], list[(k + 2) % 3]);
                if across[i][k] == i as u32 * 4 + k as u32 {
                    across[i][k] = ALONE;
                    rim[a as usize] = true;
                    rim[b as usize] = true;
                }
                if a != b && a != c {
                    let p = triangles[i].points;
                    let (u, v) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
                    let angle = u.cross(v).length().atan2(u.dot(v));
                    if angle.is_finite() {
                        turn[a as usize] += angle;
                    }
                }
            }
        }
        let bends = points
            .iter()
            .map(|list| {
                (0..3).fold(0u8, |bits, k| {
                    let p = list[k] as usize;
                    let bends = rim[p] || turn[p] > std::f32::consts::TAU + SADDLE;
                    bits | (u8::from(bends) << k)
                })
            })
            .collect();
        Self { across, bends }
    }

    /// The triangles that touch `triangle` along its edge `edge`, each
    /// with which of its own edges lies there.
    pub(crate) fn beside(
        &self,
        triangle: usize,
        edge: usize,
    ) -> impl Iterator<Item = (usize, usize)> + '_ {
        let me = triangle as u32 * 4 + edge as u32;
        let mut at = self.across.get(triangle).map_or(ALONE, |e| e[edge]);
        std::iter::from_fn(move || {
            if at == ALONE || at == me {
                return None;
            }
            let (t, e) = split(at);
            at = self.across[t][e];
            Some((t, e))
        })
    }

    /// Whether the shortest way along the surface can bend at corner `k`
    /// of `triangle`.
    pub(crate) fn bends_at(&self, triangle: usize, k: usize) -> bool {
        self.bends.get(triangle).is_some_and(|b| b & (1 << k) != 0)
    }

    /// About how many bytes it holds.
    pub(crate) fn memory_size(&self) -> usize {
        std::mem::size_of_val(self.across.as_slice()) + self.bends.len()
    }
}

/// An edge's triangle, and which of its edges it is.
fn split(edge: u32) -> (usize, usize) {
    ((edge / 4) as usize, (edge % 4) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PaintSurface;
    use mesh::PrimitiveKind;

    #[test]
    fn a_closed_shape_has_a_neighbour_across_every_edge() {
        for kind in [PrimitiveKind::Cube, PrimitiveKind::Sphere] {
            let surface = PaintSurface::of(&kind.standard().mesh());
            let links = Links::of(surface.triangles());
            for i in 0..surface.triangles().len() {
                for k in 0..3 {
                    let list: Vec<_> = links.beside(i, k).collect();
                    assert_eq!(list.len(), 1, "{kind:?} {i} {k}");
                    let (t, e) = list[0];
                    // And back again.
                    assert_eq!(links.beside(t, e).collect::<Vec<_>>(), [(i, k)]);
                    let (a, b) = (surface.triangles()[i].points, surface.triangles()[t].points);
                    let ends = |p: [Vec3; 3], k: usize| [p[k], p[(k + 1) % 3]];
                    assert!(ends(a, k).iter().all(|p| ends(b, e).contains(p)));
                }
                // Outward corners: the shortest way never bends at them.
                assert!((0..3).all(|k| !links.bends_at(i, k)));
            }
        }
    }

    fn triangle(points: [Vec3; 3]) -> PaintTriangle {
        PaintTriangle {
            points,
            uvs: [glam::Vec2::ZERO; 3],
            normal: Vec3::Z,
            slot: 0,
            face: 0,
            corners: [0; 3],
        }
    }

    #[test]
    fn open_edges_have_none_and_three_can_meet() {
        let (a, b) = (Vec3::ZERO, Vec3::X);
        let fin = |p: Vec3| triangle([a, b, p]);
        let links = Links::of(&[fin(Vec3::Y), fin(-Vec3::Y), fin(Vec3::Z)]);
        let beside = |i| {
            let mut list: Vec<_> = links.beside(i, 0).map(|(t, _)| t).collect();
            list.sort_unstable();
            list
        };
        assert_eq!(beside(0), [1, 2]);
        assert_eq!(beside(1), [0, 2]);
        assert_eq!(beside(2), [0, 1]);
        assert_eq!(links.beside(0, 1).count(), 0);
        // Every corner is on a rim here.
        assert!((0..3).all(|k| links.bends_at(0, k)));
        // Nothing, points without a place, and edges without length.
        assert_eq!(Links::of(&[]).beside(0, 0).count(), 0);
        let odd = Links::of(&[triangle([a, a, b]), triangle([Vec3::NAN, a, b])]);
        assert_eq!(odd.beside(0, 0).count(), 0);
    }

    #[test]
    fn parts_that_only_lie_close_do_not_touch() {
        let near = Vec3::Z * 1e-4;
        let one = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let links = Links::of(&[triangle(one), triangle(one.map(|p| p + near))]);
        assert!((0..3).all(|k| links.beside(0, k).count() == 0));
    }
}
