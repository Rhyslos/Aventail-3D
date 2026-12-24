//! The shading round points that moved, for the hundreds of thousands a
//! sculpting dab moves each frame (decision 0313).
//!
//! [`super::group_normals_each`] works a point's normals out from the polygons
//! round it: each polygon's facing and the angle at its corner. Asked for
//! every point a dab reshades, that works each polygon's facing out once
//! per corner, four times for a quad. [`reshade_moved`] turns it round:
//! the polygons that turned are gone through in order, each looked at once
//! (its corners' places, its facing, the angle at every corner) and added
//! straight to the sums of the points at its corners. The points are
//! shared out between the cores, each core adding only to its own, so the
//! sums are added in the same order on any number of cores, and the
//! normals are the same to the last bit as working each point out alone.

use super::corner_weight;
use crate::polygon::{FaceId, Mesh, VertexId};
use glam::Vec3;
use std::ops::Range;

/// Polygons to a block of the work: the smallest piece one core takes
/// when the turned polygons' corners are marked, and what a core passes
/// over at once when none of a block's corners are its own.
const BLOCK: usize = 4096;
/// The fewest blocks a core takes when marking is shared.
const BLOCKS_PER_CORE: usize = 2;
/// Below this many points per core, adding the weights up stays on one
/// core.
const POINTS_PER_CORE: usize = 8192;
/// Below this many moved points per core, marking the polygons that
/// turned stays on one core.
const MARKS_PER_CORE: usize = 32_768;

/// A list of bits that also says how many are set before any of them.
struct Bits {
    words: Vec<u64>,
    /// How many bits are set in the words before each word.
    before: Vec<u32>,
}

impl Bits {
    fn new(count: usize) -> Self {
        Self {
            words: vec![0; count.div_ceil(64)],
            before: Vec::new(),
        }
    }

    fn set(&mut self, i: usize) {
        if let Some(word) = self.words.get_mut(i / 64) {
            *word |= 1 << (i % 64);
        }
    }

    /// One list holding every bit set in any of `lists` (each of `count`
    /// bits): what cores marked apart, put together. The same whichever
    /// core marked what.
    fn joined(count: usize, lists: Vec<Self>) -> Self {
        let mut lists = lists.into_iter();
        let mut all = lists.next().unwrap_or_else(|| Self::new(count));
        for other in lists {
            for (word, more) in all.words.iter_mut().zip(&other.words) {
                *word |= more;
            }
        }
        all
    }

    /// Every set bit, in order; counts them so [`Self::rank`] can answer.
    fn listed(&mut self) -> Vec<u32> {
        let mut out = Vec::new();
        self.before = Vec::with_capacity(self.words.len());
        for (w, word) in self.words.iter().enumerate() {
            self.before.push(out.len() as u32);
            let mut word = *word;
            while word != 0 {
                out.push((w * 64) as u32 + word.trailing_zeros());
                word &= word - 1;
            }
        }
        out
    }

    /// Where bit `i` is among the set bits ([`Self::listed`] first), if
    /// it is set.
    fn rank(&self, i: usize) -> Option<usize> {
        let (word, before) = (*self.words.get(i / 64)?, *self.before.get(i / 64)?);
        // Inside a dab nearly every word is full: no bits to count.
        if word == u64::MAX {
            return Some(before as usize + i % 64);
        }
        let bit = 1u64 << (i % 64);
        (word & bit != 0).then(|| before as usize + (word & (bit - 1)).count_ones() as usize)
    }
}

/// What the polygons round a point add up to for one of its smooth
/// groups, while the turned polygons are gone through.
#[derive(Clone, Copy)]
struct GroupSum {
    /// The group's first corner.
    rep: u32,
    /// The first polygon added: its facing stands in for a sum of no
    /// length.
    face: u32,
    sum: Vec3,
    /// The point's next group in [`Sums::more`], counted from 1; 0 for
    /// none.
    next: u32,
}

/// The sums of one core's points: each point's first group and how many
/// polygons were added to the point, and the further groups of points
/// with several (hard edges), chained in the order they were met.
struct Sums {
    points: Vec<(GroupSum, u32)>,
    more: Vec<GroupSum>,
}

impl Sums {
    fn new(points: usize) -> Self {
        let none = GroupSum {
            rep: 0,
            face: 0,
            sum: Vec3::ZERO,
            next: 0,
        };
        Self {
            points: vec![(none, 0); points],
            more: Vec::new(),
        }
    }

    /// Adds polygon `face`'s `weight` to group `rep` of point number
    /// `at`. The first weight starts the sum, the rest are added in the
    /// order given: as [`super::group_normals_each`] adds them.
    fn add(&mut self, at: usize, rep: u32, face: u32, weight: Vec3) {
        let Some((first, count)) = self.points.get_mut(at) else {
            return;
        };
        let new = GroupSum {
            rep,
            face,
            sum: weight,
            next: 0,
        };
        *count += 1;
        if *count == 1 {
            *first = new;
            return;
        }
        if first.rep == rep {
            first.sum += weight;
            return;
        }
        // Another smooth group at this point: along its chain.
        let after = self.more.len() as u32 + 1;
        if first.next == 0 {
            first.next = after;
            self.more.push(new);
            return;
        }
        let mut link = first.next as usize - 1;
        while let Some(group) = self.more.get_mut(link) {
            if group.rep == rep {
                group.sum += weight;
                return;
            }
            if group.next == 0 {
                group.next = after;
                self.more.push(new);
                return;
            }
            link = group.next as usize - 1;
        }
    }

    /// The groups of point number `at`, in the order they were met.
    fn groups(&self, at: usize) -> impl Iterator<Item = GroupSum> + '_ {
        let first = self.points.get(at).map(|(group, _)| *group);
        std::iter::successors(first, |group| {
            self.more
                .get((group.next as usize).checked_sub(1)?)
                .copied()
        })
    }
}

/// The new shading normals after `moved` points of `mesh` moved: `found`
/// is given the first corner (as [`super::smooth_groups`] names it, in
/// `groups`) and the normal of every smooth group at every point whose
/// shading changes, the points in id order. Exactly what
/// [`super::group_normals_each`] gives for each point of
/// [`super::shading_reach`]: every corner of every polygon with a moved
/// corner (the polygons turn, and the angles at their corners change).
pub fn reshade_moved(
    mesh: &Mesh,
    groups: &[u32],
    moved: &[VertexId],
    mut found: impl FnMut(u32, Vec3),
) {
    let parts = reshade_moved_in_parts(
        mesh,
        groups,
        moved,
        Vec::with_capacity,
        |out, _, rep, normal| out.push((rep, normal)),
    );
    for (rep, normal) in parts.into_iter().flatten() {
        found(rep, normal);
    }
}

/// [`reshade_moved`] for a caller with work of its own to do for every
/// normal: `found` is called on every core, each with a part of its own
/// to add to (made by `start`, which is told how many points the core
/// has: a list with room for them, say, and anything else to gather on
/// that core), and is given the point with each of its groups' first
/// corner and normal. The parts come back in order: read one after the
/// other, they hold the points in id order, whatever the number of cores.
pub fn reshade_moved_in_parts<P: Send>(
    mesh: &Mesh,
    groups: &[u32],
    moved: &[VertexId],
    start: impl Fn(usize) -> P + Sync,
    found: impl Fn(&mut P, VertexId, u32, Vec3) + Sync,
) -> Vec<P> {
    let topology = mesh.topology();
    let (starts, corners) = mesh.face_layout();
    let slots = starts.len().saturating_sub(1);
    // The polygons with a moved corner, each once, in order.
    let marks = crate::parallel::in_parallel_from(moved.len(), MARKS_PER_CORE, |range| {
        let mut turned = Bits::new(slots);
        for v in &moved[range] {
            for face in topology.vertex_faces(*v) {
                turned.set(face.get() as usize);
            }
        }
        turned
    });
    let faces = Bits::joined(slots, marks).listed();
    // The points whose shading changes: every corner of those polygons (a
    // moved point that no polygon uses has no normal to work out). Marked
    // on every core, with the lowest and highest point of each block of
    // polygons.
    let points = mesh.point_slot_count();
    let marked =
        crate::parallel::in_parallel_from(faces.len().div_ceil(BLOCK), BLOCKS_PER_CORE, |range| {
            let mut reach = Bits::new(points);
            let spans: Vec<(u32, u32)> = range
                .map(|b| {
                    let own = &faces[b * BLOCK..((b + 1) * BLOCK).min(faces.len())];
                    let mut span = (u32::MAX, 0);
                    for &f in own {
                        for c in corners_of(starts, corners, f) {
                            reach.set(c.get() as usize);
                            span = (span.0.min(c.get()), span.1.max(c.get()));
                        }
                    }
                    span
                })
                .collect();
            (spans, reach)
        });
    let mut spans = Vec::with_capacity(faces.len().div_ceil(BLOCK));
    let mut reaches = Vec::with_capacity(marked.len());
    for (part, reach) in marked {
        spans.extend(part);
        reaches.push(reach);
    }
    let mut reach = Bits::joined(points, reaches);
    let list = reach.listed();
    // The points shared out between the cores, each a run of them in id
    // order. A core goes through the turned polygons in order and adds
    // each one's weights to its own points' sums, so a point's polygons
    // are added in the order it lists them, whatever the number of cores.
    let all = Turned {
        faces: &faces,
        spans: &spans,
        reach: &reach,
        list: &list,
    };
    crate::parallel::in_parallel_from(list.len(), POINTS_PER_CORE, |range| {
        let mut out = start(range.len());
        let sums = all.sums(mesh, groups, range.clone());
        for (point, &id) in list[range.clone()].iter().enumerate() {
            let v = VertexId::from_raw(id);
            let added = sums.points.get(point).map_or(0, |(_, n)| *n);
            // A point at the rim, with polygons that didn't turn, is
            // worked out on its own as before: their weights belong
            // between the others'.
            if added as usize != topology.vertex_faces(v).len() {
                super::group_normals_each(mesh, groups, v, |rep, normal| {
                    found(&mut out, v, rep, normal);
                });
                continue;
            }
            for group in sums.groups(point) {
                let normal = group
                    .sum
                    .try_normalize()
                    .unwrap_or_else(|| mesh.face_normal(FaceId::from_raw(group.face)));
                found(&mut out, v, group.rep, normal);
            }
        }
        out
    })
}

/// The corners of polygon `f`, from the mesh's face layout.
fn corners_of<'a>(starts: &[u32], corners: &'a [VertexId], f: u32) -> &'a [VertexId] {
    match (starts.get(f as usize), starts.get(f as usize + 1)) {
        (Some(&a), Some(&b)) => corners.get(a as usize..b as usize).unwrap_or_default(),
        _ => &[],
    }
}

/// The polygons that turned and the points they reach.
struct Turned<'a> {
    /// The turned polygons, in order.
    faces: &'a [u32],
    /// The lowest and highest point of each [`BLOCK`] of them.
    spans: &'a [(u32, u32)],
    /// The points at their corners, as bits that say each one's number
    /// in `list`.
    reach: &'a Bits,
    list: &'a [u32],
}

impl Turned<'_> {
    /// What the turned polygons add up to at the points numbered `own`
    /// in the list: each polygon with a corner among them looked at once.
    fn sums(&self, mesh: &Mesh, groups: &[u32], own: Range<usize>) -> Sums {
        let mut sums = Sums::new(own.len());
        let (Some(&lowest), Some(&highest)) = (
            self.list.get(own.start),
            self.list.get(own.end.saturating_sub(1)),
        ) else {
            return sums;
        };
        let (starts, corners) = mesh.face_layout();
        let mut at: Vec<Vec3> = Vec::new();
        for (b, (low, high)) in self.spans.iter().enumerate() {
            // A block with no corner among these points is another core's.
            if *high < lowest || *low > highest {
                continue;
            }
            let block = &self.faces[b * BLOCK..((b + 1) * BLOCK).min(self.faces.len())];
            for &f in block {
                let own_corners = corners_of(starts, corners, f);
                let ours = |c: &VertexId| (lowest..=highest).contains(&c.get());
                if !own_corners.iter().any(ours) {
                    continue;
                }
                at.clear();
                let mut whole = true;
                for c in own_corners {
                    let place = mesh.position(*c);
                    whole &= place.is_some();
                    at.push(place.unwrap_or(Vec3::ZERO));
                }
                // With a corner missing (a broken mesh), the facing leaves
                // its sides out, as [`Mesh::face_normal`] does.
                let normal = if whole {
                    facing(&at)
                } else {
                    mesh.face_normal(FaceId::from_raw(f))
                };
                // Round the corners with the one before kept at hand.
                let (Some(&first), Some(&last)) = (at.first(), at.last()) else {
                    continue;
                };
                let start = starts.get(f as usize).copied().unwrap_or(0) as usize;
                let mut previous = last;
                for (i, (c, &here)) in own_corners.iter().zip(&at).enumerate() {
                    let before = std::mem::replace(&mut previous, here);
                    if !ours(c) {
                        continue;
                    }
                    // Its number among these points.
                    let rank = self.reach.rank(c.get() as usize);
                    let Some(point) = rank.and_then(|r| r.checked_sub(own.start)) else {
                        continue;
                    };
                    let next = at.get(i + 1).copied().unwrap_or(first);
                    let k = start + i;
                    let rep = groups.get(k).copied().unwrap_or(k as u32);
                    sums.add(point, rep, f, corner_weight(normal, before, here, next));
                }
            }
        }
        sums
    }
}

/// The facing of a polygon with corners at `at`: [`Mesh::face_normal`]
/// to the last bit, from places already looked up.
fn facing(at: &[Vec3]) -> Vec3 {
    let mut normal = Vec3::ZERO;
    for (i, p) in at.iter().enumerate() {
        // The side to the next corner, the last back to the first.
        let q = at.get(i + 1).unwrap_or(&at[0]);
        normal += Vec3::new(
            (p.y - q.y) * (p.z + q.z),
            (p.z - q.z) * (p.x + q.x),
            (p.x - q.x) * (p.y + q.y),
        );
    }
    normal.try_normalize().unwrap_or(Vec3::Z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shading::{Hardness, group_normals_each, shading_reach, smooth_groups_with};

    /// What working each point out on its own gives: the reference.
    fn one_by_one(mesh: &Mesh, groups: &[u32], moved: &[VertexId]) -> Vec<(u32, [u32; 3])> {
        let mut out = Vec::new();
        for v in shading_reach(mesh, moved) {
            group_normals_each(mesh, groups, v, |rep, n| {
                out.push((rep, n.to_array().map(f32::to_bits)));
            });
        }
        out
    }

    fn at_once(mesh: &Mesh, groups: &[u32], moved: &[VertexId]) -> Vec<(u32, [u32; 3])> {
        let mut out = Vec::new();
        reshade_moved(mesh, groups, moved, |rep, n| {
            out.push((rep, n.to_array().map(f32::to_bits)));
        });
        out
    }

    /// A deterministic scramble of `i`.
    fn noise(i: u32) -> f32 {
        let x = i.wrapping_mul(0x9E37_79B9).rotate_left(13) ^ 0x5bd1_e995;
        (x % 2001) as f32 / 1000.0 - 1.0
    }

    #[test]
    fn the_normals_are_bit_for_bit_what_each_point_alone_gives() {
        // Enough polygons for several blocks and cores, shaded both ways,
        // with a few points, a patch, and everything moved.
        let mut mesh = crate::samples::heavy_ball(40_000, 100.0);
        let all: Vec<VertexId> = mesh.vertices().map(|(v, _)| v).collect();
        let pushed: Vec<(VertexId, Vec3)> = mesh
            .vertices()
            .map(|(v, p)| (v, p + Vec3::new(noise(v.get()), noise(v.get() + 7), 0.3)))
            .collect();
        mesh.set_positions(&pushed);
        for hardness in [Hardness::Marked, Hardness::ByAngle(30.0)] {
            let groups = smooth_groups_with(&mesh, hardness);
            for moved in [&all[..0], &all[100..103], &all[5_000..17_000], &all[..]] {
                assert_eq!(
                    at_once(&mesh, &groups, moved),
                    one_by_one(&mesh, &groups, moved),
                    "{hardness:?}, {} moved",
                    moved.len()
                );
            }
        }
    }

    #[test]
    fn hard_edges_polygons_with_many_corners_and_loose_points_agree_too() {
        // A cube (hard edges all round: several groups a point), a
        // cylinder (caps of many corners) and a point no polygon uses.
        for kind in [crate::PrimitiveKind::Cube, crate::PrimitiveKind::Cylinder] {
            let mut mesh = kind.standard().mesh();
            let loose = mesh.add_vertex(Vec3::splat(3.0)).expect("a point");
            let all: Vec<VertexId> = mesh.vertices().map(|(v, _)| v).collect();
            let groups = smooth_groups_with(&mesh, Hardness::Marked);
            for moved in [&all[..], &all[..1], &[loose][..]] {
                assert_eq!(
                    at_once(&mesh, &groups, moved),
                    one_by_one(&mesh, &groups, moved)
                );
            }
        }
    }

    #[test]
    fn polygons_with_no_area_fall_back_as_before() {
        // Every point of a polygon in one place: its sum has no length.
        let mut mesh = crate::PrimitiveKind::Plane.standard().mesh();
        let all: Vec<VertexId> = mesh.vertices().map(|(v, _)| v).collect();
        let squashed: Vec<(VertexId, Vec3)> = all.iter().map(|v| (*v, Vec3::ONE)).collect();
        mesh.set_positions(&squashed);
        let groups = smooth_groups_with(&mesh, Hardness::Marked);
        assert_eq!(
            at_once(&mesh, &groups, &all),
            one_by_one(&mesh, &groups, &all)
        );
        // Points that aren't in the mesh are passed over.
        let gone = [VertexId::from_raw(9_999_999)];
        assert_eq!(at_once(&mesh, &groups, &gone), Vec::new());
    }

    #[test]
    fn the_parts_hold_the_same_on_any_number_of_cores() {
        // Each core's list read after the other gives the points in id
        // order with their groups, whatever the number of cores.
        let mut mesh = crate::samples::heavy_ball(140_000, 100.0);
        let pushed: Vec<(VertexId, Vec3)> = mesh
            .vertices()
            .map(|(v, p)| (v, p * (1.0 + noise(v.get()) * 0.02)))
            .collect();
        mesh.set_positions(&pushed);
        let all: Vec<VertexId> = mesh.vertices().map(|(v, _)| v).collect();
        let groups = smooth_groups_with(&mesh, Hardness::ByAngle(30.0));
        let (_, corners) = mesh.face_layout();
        for moved in [&all[..], &all[7_000..9_000]] {
            let expected = one_by_one(&mesh, &groups, moved);
            for cores in [1, 2, 3, 4, 7, 32] {
                let parts = crate::parallel::with_cores(cores, || {
                    reshade_moved_in_parts(
                        &mesh,
                        &groups,
                        moved,
                        // Each core's part: how many points it was told it
                        // has, and its list.
                        |points| (points, Vec::new()),
                        |(_, out), v, rep, n| {
                            // The point given is the one the group is at.
                            assert_eq!(corners[rep as usize], v);
                            out.push((rep, n.to_array().map(f32::to_bits)));
                        },
                    )
                });
                assert!(parts.len() <= cores);
                // Every point a core has gave at least one group.
                assert!(parts.iter().all(|(points, out)| out.len() >= *points));
                let told: usize = parts.iter().map(|(points, _)| points).sum();
                assert_eq!(told, shading_reach(&mesh, moved).len());
                let got: Vec<_> = parts.into_iter().flat_map(|(_, out)| out).collect();
                assert_eq!(got, expected, "{cores} cores, {} moved", moved.len());
            }
        }
    }

    #[test]
    fn points_numbered_all_over_the_shape_agree_on_any_number_of_cores() {
        // A grid whose points were made in a scrambled order: nearly every
        // polygon has corners among several cores' points, so each of
        // them looks at it and adds only its own corners' weights.
        let side = 200usize;
        let count = (side + 1) * (side + 1);
        let place = |i: usize| {
            let (x, y) = ((i % (side + 1)) as f32, (i / (side + 1)) as f32);
            Vec3::new(x, y, noise(i as u32) * 0.4)
        };
        // Grid point `i` is the mesh's point `scrambled[i]`.
        let mut order: Vec<usize> = (0..count).collect();
        order.sort_by_key(|i| (*i as u32).wrapping_mul(0x9E37_79B9));
        let mut scrambled = vec![VertexId::from_raw(0); count];
        let mut mesh = Mesh::new();
        for i in order {
            scrambled[i] = mesh.add_vertex(place(i)).expect("a point");
        }
        for y in 0..side {
            for x in 0..side {
                let at = |x: usize, y: usize| scrambled[y * (side + 1) + x];
                mesh.add_face(&[at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1)])
                    .expect("a polygon");
            }
        }
        let all: Vec<VertexId> = mesh.vertices().map(|(v, _)| v).collect();
        let groups = smooth_groups_with(&mesh, Hardness::ByAngle(20.0));
        for moved in [&all[..], &all[3_000..21_000]] {
            let expected = one_by_one(&mesh, &groups, moved);
            for cores in [1, 2, 3, 4] {
                let got = crate::parallel::with_cores(cores, || at_once(&mesh, &groups, moved));
                assert!(got == expected, "{cores} cores, {} moved", moved.len());
            }
        }
    }

    #[test]
    fn a_points_groups_are_summed_apart_in_the_order_met() {
        let mut sums = Sums::new(3);
        let w = |x: f32| Vec3::new(x, 0.0, 0.0);
        // Point 1: three groups, their polygons mixed.
        for (rep, face, x) in [
            (7, 20, 1.0),
            (9, 21, 2.0),
            (7, 22, 4.0),
            (5, 23, 8.0),
            (9, 24, 16.0),
        ] {
            sums.add(1, rep, face, w(x));
        }
        // Point 2: one group; point 0: nothing; a point past the end is
        // passed over.
        sums.add(2, 3, 30, w(0.5));
        sums.add(2, 3, 31, w(0.25));
        sums.add(3, 1, 1, w(1.0));
        let of = |at: usize| -> Vec<(u32, u32, f32)> {
            sums.groups(at).map(|g| (g.rep, g.face, g.sum.x)).collect()
        };
        assert_eq!(of(1), vec![(7, 20, 5.0), (9, 21, 18.0), (5, 23, 8.0)]);
        assert_eq!(of(2), vec![(3, 30, 0.75)]);
        assert_eq!(sums.points[1].1, 5);
        assert_eq!(sums.points[2].1, 2);
        assert_eq!(sums.points[0].1, 0);
        assert!(of(3).is_empty());
    }

    #[test]
    fn a_facing_from_places_at_hand_is_the_meshs_own() {
        let mut mesh = crate::PrimitiveKind::Cylinder.standard().mesh();
        let pushed: Vec<(VertexId, Vec3)> = mesh
            .vertices()
            .map(|(v, p)| (v, p + Vec3::new(noise(v.get()), noise(v.get() + 3), 0.1)))
            .collect();
        mesh.set_positions(&pushed);
        for (face, own) in mesh.faces() {
            let at: Vec<Vec3> = own.iter().map(|c| mesh.position(*c).unwrap()).collect();
            assert_eq!(
                facing(&at).to_array().map(f32::to_bits),
                mesh.face_normal(face).to_array().map(f32::to_bits)
            );
        }
        // No corners, or every corner in one place: straight up.
        assert_eq!(facing(&[]), Vec3::Z);
        assert_eq!(facing(&[Vec3::ONE; 4]), Vec3::Z);
    }

    #[test]
    fn bits_marked_apart_join_into_one_list() {
        let mut a = Bits::new(130);
        let mut b = Bits::new(130);
        a.set(1);
        a.set(129);
        b.set(64);
        b.set(1);
        let mut all = Bits::joined(130, vec![a, b]);
        assert_eq!(all.listed(), vec![1, 64, 129]);
        assert!(Bits::joined(130, Vec::new()).listed().is_empty());
    }

    #[test]
    fn bits_list_and_rank_in_order() {
        let mut bits = Bits::new(200);
        for i in [3usize, 64, 65, 190, 199, 500] {
            bits.set(i);
        }
        assert_eq!(bits.listed(), vec![3, 64, 65, 190, 199]);
        assert_eq!(bits.rank(3), Some(0));
        assert_eq!(bits.rank(65), Some(2));
        assert_eq!(bits.rank(199), Some(4));
        assert_eq!(bits.rank(4), None);
        assert_eq!(bits.rank(5000), None);
        // A full word: every bit's place is its own number past the
        // bits before.
        let mut full = Bits::new(200);
        for i in [5usize, 130].into_iter().chain(64..128) {
            full.set(i);
        }
        assert_eq!(full.listed().len(), 66);
        for i in 64..128 {
            assert_eq!(full.rank(i), Some(1 + i - 64));
        }
        assert_eq!(full.rank(130), Some(65));
        assert_eq!(full.rank(129), None);
    }
}
