//! Which of two polygons of *one* shape shows where they lie over each
//! other in one plane ([decision 0372](../../../docs/decisions/0372-marks-seen-on-any-model.md)).
//!
//! Two shapes joined into one bring this about: a cylinder as high as the
//! cube it stands in, a plate laid on a floor. Rounding then picks one of
//! the two pixel by pixel, another way in each picture while the view
//! turns, which over a large area is flashing and can bring on a seizure.
//! `leads` ends that between shapes; this ends it inside one.
//!
//! Polygons are sorted into the planes they lie in, and in each plane into
//! *patches* that hang together by their edges. A patch that lies over an
//! earlier one gets the next free *layer*, and is drawn a hair nearer for
//! each, as `leads` does for whole shapes: so the patch with the later
//! polygons always shows. Nearly every polygon has layer 0 and is drawn
//! exactly where it is.
//!
//! How far a hair is in depth depends on which way the face lies, and a
//! corner that is shaded softly doesn't say: its direction is bent towards
//! the faces beside it. At a shallow angle that made the hair eight times
//! too thin, and the two flickered after all. So patches that lie over each
//! other, and every patch big enough for its flicker to matter (it may lie
//! in one plane with another *shape*), bring their true facing along.

use glam::{Vec2, Vec3};
use mesh::Mesh;
use std::collections::HashMap;

/// The highest layer: more patches than these over one spot share it.
pub(crate) const HIGHEST: u8 = 3;

/// Shapes with more polygons than this are drawn as they are: looking
/// through them would hold up the work on them, and what is sculpted or
/// scanned has no two faces in one plane.
const UP_TO: usize = 200_000;

/// How much finer than one the facing of planes is told apart by, first
/// roughly: an odd number, so that the facings shapes really have (along
/// an axis, half way between two) lie well inside a step.
const FACING_STEPS: f32 = 1013.0;

/// A patch of at least this share of the shape's surface brings its true
/// facing along: so there are at most a hundred of them.
const BIG: f32 = 0.01;

/// What a polygon brings along to the graphics card, above its material
/// slot: its layer in the lowest two bits, and above them its true facing,
/// or 0 in all for nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Lie {
    code: u32,
    /// Whether it lies over another, or under one, and not only is big.
    shared: bool,
}

impl Lie {
    fn new(layer: u8, facing: Vec3, shared: bool) -> Self {
        Self {
            code: u32::from(layer) | packed(facing) << 2,
            shared,
        }
    }

    pub(crate) fn layer(self) -> u8 {
        (self.code & 3) as u8
    }

    /// All there is to say of it.
    pub(crate) fn whole(self) -> u32 {
        self.code
    }

    /// What the vertices carry, given the directions its corners are
    /// shaded by: nothing for a polygon that only is big, when those are
    /// its own facing.
    pub(crate) fn for_corners(self, mut shaded: impl Iterator<Item = Vec3>) -> u32 {
        let Some(facing) = unpacked(self.code >> 2) else {
            return 0;
        };
        // (Half a degree.)
        let bent = |n: Vec3| n.dot(facing).abs() < 0.999_96 * n.length();
        if self.shared || shaded.any(bent) {
            self.code
        } else {
            0
        }
    }
}

/// The most either half of a packed facing counts to.
const HALF: f32 = 4094.0;

/// `facing` in 24 bits, never 0: unfolded onto a square, 12 bits each way
/// (`true_facing` in the shader folds it again).
fn packed(facing: Vec3) -> u32 {
    let n = facing / facing.abs().element_sum().max(1e-12);
    let flat = if n.z >= 0.0 {
        n.truncate()
    } else {
        let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
        Vec2::new((1.0 - n.y.abs()) * sign(n.x), (1.0 - n.x.abs()) * sign(n.y))
    };
    let step = |v: f32| ((v * 0.5 + 0.5) * HALF).round().clamp(0.0, HALF) as u32 + 1;
    step(flat.x) | step(flat.y) << 12
}

/// The facing that was packed; none in 0.
fn unpacked(bits: u32) -> Option<Vec3> {
    if bits == 0 {
        return None;
    }
    let half = |bits: u32| (bits & 0xfff).saturating_sub(1) as f32 / HALF * 2.0 - 1.0;
    let flat = Vec2::new(half(bits), half(bits >> 12));
    let z = 1.0 - flat.x.abs() - flat.y.abs();
    let fold = (-z).max(0.0);
    let back = |v: f32| if v >= 0.0 { v - fold } else { v + fold };
    Vec3::new(back(flat.x), back(flat.y), z).try_normalize()
}

/// One polygon in its plane.
#[derive(Debug, Clone, Copy)]
struct Flat {
    /// Its plane's facing, roughly, the same for both of its sides.
    facing: [i16; 3],
    /// How far its plane is from the middle of the shape's space.
    away: f32,
    /// The polygon's number.
    face: u32,
    /// Its facing, and how large it is.
    out: Vec3,
    area: f32,
}

/// How each polygon of `mesh` lies, by its number; empty when there is
/// nothing to say of any.
pub(crate) fn of(mesh: &Mesh) -> Vec<Lie> {
    let (starts, corners) = mesh.face_layout();
    let count = starts.len().saturating_sub(1);
    if !(1..=UP_TO).contains(&count) {
        return Vec::new();
    }
    let place = |k: usize| mesh.position(corners[k]).unwrap_or(Vec3::ZERO);
    let mut size = 0.0_f32;
    let mut surface = 0.0_f64;
    let mut flats = Vec::with_capacity(count);
    for (face, pair) in starts.windows(2).enumerate() {
        let (a, b) = (pair[0] as usize, pair[1] as usize);
        if b < a + 3 {
            continue;
        }
        // Newell's method, measured from the first corner.
        let first = place(a);
        let mut twice = Vec3::ZERO;
        let mut last = place(b - 1) - first;
        for k in a..b {
            let here = place(k) - first;
            twice += last.cross(here);
            last = here;
        }
        let Some(mut out) = twice.try_normalize() else {
            continue;
        };
        size = size.max(first.abs().max_element());
        let area = twice.length() * 0.5;
        surface += f64::from(area);
        // Both of its sides are drawn: a face turned the other way lies
        // in the same plane.
        let lead = out.abs();
        let turned = if lead.x > 0.3 {
            out.x < 0.0
        } else if lead.y > 0.3 {
            out.y < 0.0
        } else {
            out.z < 0.0
        };
        if turned {
            out = -out;
        }
        flats.push(Flat {
            facing: (out * FACING_STEPS).round().as_i16vec3().to_array(),
            away: out.dot(first),
            face: face as u32,
            out,
            area,
        });
    }
    if !size.is_finite() || !surface.is_finite() {
        return Vec::new();
    }
    flats.sort_unstable_by(|a, b| {
        let by_place = a.away.total_cmp(&b.away).then(a.face.cmp(&b.face));
        a.facing.cmp(&b.facing).then(by_place)
    });
    // Planes nearer each other than this are one: what rounding comes to.
    let near = size * 4e-6 + 1e-4;
    let big = surface as f32 * BIG;
    let mut lies = Vec::new();
    let mut give = |face: u32, lie: Lie| {
        if lies.is_empty() {
            lies = vec![Lie::default(); count];
        }
        lies[face as usize] = lie;
    };
    for plane in flats.chunk_by_mut(|a, b| a.facing == b.facing && b.away - a.away <= near) {
        // As its largest polygon says best.
        let best = plane.iter().max_by(|a, b| a.area.total_cmp(&b.area));
        let out = best.map_or(Vec3::Z, |flat| flat.out);
        if let [only] = plane {
            if only.area >= big {
                give(only.face, Lie::new(0, out, false));
            }
            continue;
        }
        plane.sort_unstable_by_key(|flat| flat.face);
        lay(mesh, plane, out, big, &mut give);
    }
    lies
}

/// A patch of polygons in one plane that hang together by their edges.
struct Patch {
    /// Its polygons, each with its corners laid flat.
    faces: Vec<(u32, Vec<Vec2>)>,
    low: Vec2,
    high: Vec2,
    area: f32,
    layer: u8,
    shared: bool,
}

/// Finds the patches of `plane`, whose polygons all face `out`, and tells
/// `give` how the polygons lie of those that are `big` or lie over each
/// other.
fn lay(mesh: &Mesh, plane: &[Flat], out: Vec3, big: f32, give: &mut impl FnMut(u32, Lie)) {
    let (starts, corners) = mesh.face_layout();
    let around =
        |face: u32| &corners[starts[face as usize] as usize..starts[face as usize + 1] as usize];
    // Which patch each polygon is in: joined where two share an edge.
    let mut parent: Vec<u32> = (0..plane.len() as u32).collect();
    fn root(parent: &mut [u32], mut i: u32) -> u32 {
        while parent[i as usize] != i {
            parent[i as usize] = parent[parent[i as usize] as usize];
            i = parent[i as usize];
        }
        i
    }
    let mut sides: HashMap<[u32; 2], u32> = HashMap::with_capacity(plane.len() * 4);
    for (i, flat) in plane.iter().enumerate() {
        let corners = around(flat.face);
        for (k, a) in corners.iter().enumerate() {
            let (a, b) = (a.get(), corners[(k + 1) % corners.len()].get());
            let other = *sides.entry([a.min(b), a.max(b)]).or_insert(i as u32);
            let (x, y) = (root(&mut parent, i as u32), root(&mut parent, other));
            // The earlier polygon stands for them all.
            parent[x.max(y) as usize] = x.min(y);
        }
    }
    let roots: Vec<u32> = (0..plane.len() as u32)
        .map(|i| root(&mut parent, i))
        .collect();
    if roots.iter().all(|r| *r == 0) {
        if plane.iter().map(|flat| flat.area).sum::<f32>() >= big {
            for flat in plane {
                give(flat.face, Lie::new(0, out, false));
            }
        }
        return;
    }
    let u = out.any_orthonormal_vector();
    let v = out.cross(u);
    let mut patches: Vec<Patch> = Vec::new();
    let mut patch_of: HashMap<u32, usize> = HashMap::new();
    for (Flat { face, area, .. }, root) in plane.iter().zip(&roots) {
        let flat: Vec<Vec2> = around(*face)
            .iter()
            .filter_map(|v| mesh.position(*v))
            .map(|p| Vec2::new(p.dot(u), p.dot(v)))
            .collect();
        let low = flat.iter().copied().fold(Vec2::MAX, Vec2::min);
        let high = flat.iter().copied().fold(Vec2::MIN, Vec2::max);
        let number = *patch_of.entry(*root).or_insert_with(|| {
            patches.push(Patch {
                faces: Vec::new(),
                low,
                high,
                area: 0.0,
                layer: 0,
                shared: false,
            });
            patches.len() - 1
        });
        let patch = &mut patches[number];
        patch.low = patch.low.min(low);
        patch.high = patch.high.max(high);
        patch.area += area;
        patch.faces.push((*face, flat));
    }
    // From left to right, each against those that reach as far.
    let mut order: Vec<usize> = (0..patches.len()).collect();
    order.sort_by(|a, b| patches[*a].low.x.total_cmp(&patches[*b].low.x));
    let mut over: Vec<Vec<usize>> = vec![Vec::new(); patches.len()];
    let mut open: Vec<usize> = Vec::new();
    let mut tries = 0usize;
    for here in order {
        open.retain(|before| patches[*before].high.x > patches[here].low.x);
        for &before in &open {
            tries += 1;
            if tries > MOST_TRIES {
                break;
            }
            if lies_over(&patches[here], &patches[before]) {
                over[here.max(before)].push(here.min(before));
            }
        }
        open.push(here);
    }
    // In the polygons' own order, the later ones above.
    for i in 0..patches.len() {
        let taken = over[i].iter().fold(0u8, |t, o| t | 1 << patches[*o].layer);
        let above = over[i].iter().map(|o| patches[*o].layer + 1).max();
        let layer = above.unwrap_or(0).min(HIGHEST);
        // (Higher than all it lies over, or, past the highest, free.)
        patches[i].layer = if taken & (1 << layer) == 0 {
            layer
        } else {
            (0..=HIGHEST)
                .find(|l| taken & (1 << l) == 0)
                .unwrap_or(HIGHEST)
        };
        for o in &over[i] {
            patches[*o].shared = true;
        }
        patches[i].shared |= !over[i].is_empty();
    }
    for patch in &patches {
        if patch.shared || patch.area >= big {
            for (face, _) in &patch.faces {
                give(*face, Lie::new(patch.layer, out, patch.shared));
            }
        }
    }
}

/// How many pairs of patches in one plane are looked at, at most.
const MOST_TRIES: usize = 2_000_000;

/// Whether some polygon of `a` covers part of one of `b`, by more than
/// they touch.
fn lies_over(a: &Patch, b: &Patch) -> bool {
    let apart = |low: Vec2, high: Vec2, other_low: Vec2, other_high: Vec2| {
        let room = (high - low).min(other_high - other_low) * 1e-3;
        (low.max(other_low) + room)
            .cmpge(high.min(other_high))
            .any()
    };
    if apart(a.low, a.high, b.low, b.high) {
        return false;
    }
    let boxed = |patch: &Patch| -> Vec<(Vec2, Vec2)> {
        let around = |p: &(u32, Vec<Vec2>)| {
            let low = p.1.iter().copied().fold(Vec2::MAX, Vec2::min);
            (low, p.1.iter().copied().fold(Vec2::MIN, Vec2::max))
        };
        patch.faces.iter().map(around).collect()
    };
    let (boxes_a, boxes_b) = (boxed(a), boxed(b));
    // Big patches both: that their boxes cross is taken for enough (a
    // layer too many costs nothing but a few vertices).
    if boxes_a.len() * boxes_b.len() > 1_000_000 {
        return true;
    }
    a.faces.iter().zip(&boxes_a).any(|((_, p), (low, high))| {
        b.faces
            .iter()
            .zip(&boxes_b)
            .any(|((_, q), (l, h))| !apart(*low, *high, *l, *h) && polygons_cross(p, q))
    })
}

/// Whether polygons `p` and `q` share more than an edge or a corner. For
/// hollow ones it may say yes where they only lie round each other.
fn polygons_cross(p: &[Vec2], q: &[Vec2]) -> bool {
    // Parted by a line along a side of either.
    let parted_by = |p: &[Vec2], q: &[Vec2]| {
        (0..p.len()).any(|i| {
            let side = p[(i + 1) % p.len()] - p[i];
            let Some(across) = side.perp().try_normalize() else {
                return false;
            };
            let reach = |of: &[Vec2]| {
                of.iter().fold((f32::MAX, f32::MIN), |(l, h), c| {
                    let at = c.dot(across);
                    (l.min(at), h.max(at))
                })
            };
            let ((l1, h1), (l2, h2)) = (reach(p), reach(q));
            let room = (h1 - l1).min(h2 - l2) * 1e-3;
            h1.min(h2) <= l1.max(l2) + room
        })
    };
    !parted_by(p, q) && !parted_by(q, p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mesh::PrimitiveKind;

    fn cube() -> Mesh {
        PrimitiveKind::Cube.standard().mesh()
    }

    /// `shapes` as one mesh, each moved and scaled.
    fn joined(shapes: &[(Mesh, Vec3, Vec3)]) -> Mesh {
        let mut out = Mesh::new();
        for (shape, by, scale) in shapes {
            let ids: HashMap<_, _> = shape
                .vertices()
                .map(|(v, p)| (v, out.add_vertex(p * *scale + *by).expect("room")))
                .collect();
            for (_, corners) in shape.faces() {
                let corners: Vec<_> = corners.iter().map(|v| ids[v]).collect();
                out.add_face(&corners).expect("a face");
            }
        }
        out
    }

    /// The layer of each polygon; none when all are 0.
    fn layers_of(mesh: &Mesh) -> Option<Vec<u8>> {
        let layers: Vec<u8> = of(mesh).iter().map(|lie| lie.layer()).collect();
        layers.iter().any(|l| *l > 0).then_some(layers)
    }

    fn count(layers: &Option<Vec<u8>>, layer: u8) -> usize {
        layers
            .as_ref()
            .map_or(0, |l| l.iter().filter(|v| **v == layer).count())
    }

    #[test]
    fn shapes_as_they_come_have_no_layers() {
        for kind in PrimitiveKind::ALL {
            assert_eq!(layers_of(&kind.standard().mesh()), None, "{kind:?}");
        }
        assert_eq!(layers_of(&Mesh::new()), None);
        // Cubes apart, in one row: their tops share a plane, not a spot.
        let row = [0.0, 150.0, 300.0].map(|x| (cube(), Vec3::X * x, Vec3::ONE));
        assert_eq!(layers_of(&joined(&row)), None);
        // Side by side they touch along an edge.
        let touching = [0.0, 100.0].map(|x| (cube(), Vec3::new(x, 0.0, 0.0), Vec3::ONE));
        let layers = layers_of(&joined(&touching));
        // (The two sides pressed together do lie over each other.)
        assert_eq!(count(&layers, 1), 1);
    }

    #[test]
    fn of_two_faces_in_one_plane_the_later_one_is_above() {
        let cylinder = PrimitiveKind::Cylinder.standard().mesh();
        let both = joined(&[
            (cube(), Vec3::ZERO, Vec3::ONE),
            (cylinder.clone(), Vec3::ZERO, Vec3::ONE),
        ]);
        let layers = layers_of(&both).expect("its ends lie on the cube's");
        // The cube is below, everywhere.
        assert!(layers[..6].iter().all(|l| *l == 0));
        // Of the cylinder only the two ends are above.
        let (starts, corners) = both.face_layout();
        for (f, layer) in layers.iter().enumerate().skip(6) {
            let around = &corners[starts[f] as usize..starts[f + 1] as usize];
            let z: Vec<f32> = around
                .iter()
                .map(|v| both.position(*v).expect("there").z)
                .collect();
            let end = z.iter().all(|other| (other - z[0]).abs() < 1e-3);
            assert_eq!(*layer, u8::from(end), "polygon {f}");
        }
        // The other way round, the cube's.
        let turned = joined(&[
            (cylinder, Vec3::ZERO, Vec3::ONE),
            (cube(), Vec3::ZERO, Vec3::ONE),
        ]);
        let layers = layers_of(&turned).expect("in one plane");
        assert_eq!(layers[layers.len() - 6..].iter().sum::<u8>(), 2);
    }

    #[test]
    fn copies_on_a_spot_each_get_their_own_layer() {
        let ball = mesh::samples::heavy_ball(900, 100.0);
        for (scale, by) in [(1.0, Vec3::ZERO), (0.01, Vec3::new(3000.0, -2000.0, 5.0))] {
            let copies = vec![(ball.clone(), by, Vec3::splat(scale)); 3];
            let layers = layers_of(&joined(&copies)).expect("three over each other");
            let one = ball.face_count();
            // (Slivers at the poles have no plane to speak of.)
            for (copy, part) in layers.chunks(one).enumerate() {
                let right = part.iter().filter(|l| **l == copy as u8).count();
                assert!(right * 100 >= one * 97, "{right} of {one} in {copy}");
            }
        }
        // More than there are layers: survived.
        let heap = vec![(cube(), Vec3::ZERO, Vec3::ONE); 9];
        assert!(layers_of(&joined(&heap)).is_some_and(|l| l.iter().all(|l| *l <= HIGHEST)));
    }

    #[test]
    fn a_floor_of_tiles_is_one_patch_and_a_plate_on_it_another() {
        let mut floor = Mesh::new();
        const N: usize = 40;
        let points: Vec<_> = (0..=N)
            .flat_map(|j| (0..=N).map(move |i| Vec3::new(i as f32, j as f32, 0.0) * 10.0))
            .collect();
        let ids: Vec<_> = points
            .iter()
            .map(|p| floor.add_vertex(*p).expect("room"))
            .collect();
        for j in 0..N {
            for i in 0..N {
                let at = j * (N + 1) + i;
                let around = [ids[at], ids[at + 1], ids[at + N + 2], ids[at + N + 1]];
                floor.add_face(&around).expect("a tile");
            }
        }
        assert_eq!(layers_of(&floor), None);
        let both = joined(&[
            (floor, Vec3::ZERO, Vec3::ONE),
            (cube(), Vec3::new(200.0, 200.0, 0.0), Vec3::splat(0.5)),
        ]);
        let layers = layers_of(&both).expect("the cube stands on it");
        assert_eq!(layers.iter().map(|l| usize::from(*l)).sum::<usize>(), 1);
    }

    #[test]
    fn a_facing_survives_its_packing() {
        for i in 0..5000 {
            let (a, b) = (i as f32 * 0.737, i as f32 / 2500.0 - 1.0);
            let round = (1.0 - b * b).max(0.0).sqrt();
            let facing = Vec3::new(a.cos() * round, a.sin() * round, b);
            let back = unpacked(packed(facing)).expect("never 0");
            assert!(back.distance(facing) < 1e-3, "{facing} {back}");
            assert!(packed(facing) < 1 << 24);
        }
        for axis in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_Z, Vec3::NEG_X] {
            let back = unpacked(packed(axis)).expect("never 0");
            assert!(back.distance(axis) < 4e-4, "{axis} {back}");
        }
        assert_eq!(unpacked(0), None);
        assert!(crate::SHADER_SOURCE.contains("/ 4094.0"));
        assert_eq!(HALF, 4094.0);
    }

    #[test]
    fn big_flat_faces_shaded_softly_bring_their_true_facing() {
        // As it comes, a cube's corners are shaded by each face's own
        // facing: there is nothing to bring.
        let hard = crate::MeshGeometry::new(&cube());
        assert!(hard.cold.iter().all(|v| v.material == 0));
        // Shaded softly, each face gets corners of its own.
        let soft = joined(&[(cube(), Vec3::ZERO, Vec3::ONE)]);
        let geometry = crate::MeshGeometry::new(&soft);
        assert_eq!(geometry.vertex_count(), 24);
        assert_eq!(geometry.highest_layer(), 0);
        let mut facings = std::collections::BTreeSet::new();
        for v in &geometry.cold {
            assert_eq!(v.slot(), 0);
            let facing = unpacked(v.material >> 8).expect("a facing");
            assert!(facing.abs().max_element() > 0.9999, "{facing}");
            facings.insert(v.material);
        }
        assert_eq!(facings.len(), 3, "both sides of a plane count as one");
        // The shading itself is as it was: bent at every corner.
        assert!(
            geometry
                .hot
                .iter()
                .all(|v| v.normal.iter().all(|c| c.abs() < 0.9))
        );
        // A ball has no face that is big.
        let ball = mesh::samples::heavy_ball(900, 100.0);
        assert!(of(&ball).iter().all(|lie| *lie == Lie::default()));
        // Bent out of its plane, a face's facing no longer fits.
        let mut bent = soft.clone();
        let (v, p) = soft.vertices().next().expect("a point");
        bent.set_position(v, p + Vec3::splat(5.0));
        assert!(geometry.layers_still_right(&soft));
        assert!(!geometry.layers_still_right(&bent));
    }

    #[test]
    fn moving_points_into_a_plane_asks_for_the_geometry_afresh() {
        let before = joined(&[
            (cube(), Vec3::ZERO, Vec3::ONE),
            (cube(), Vec3::new(20.0, 20.0, 30.0), Vec3::splat(0.5)),
        ]);
        let geometry = crate::MeshGeometry::new(&before);
        assert_eq!(geometry.highest_layer(), 0);
        // The small cube's top from 80 up to the big one's, at 100.
        let mut after = before.clone();
        let top: Vec<_> = before
            .vertices()
            .filter(|(_, p)| (p.z - 80.0).abs() < 1e-3)
            .collect();
        assert_eq!(top.len(), 4);
        for up in [99.0, 100.0] {
            for (v, p) in &top {
                after.set_position(*v, p.with_z(up));
            }
            let moved: Vec<_> = top.iter().map(|(v, _)| *v).collect();
            let still = up < 100.0;
            assert_eq!(geometry.layers_still_right(&after), still, "{up}");
            assert_eq!(geometry.can_follow(&before, &after, &moved), still);
        }
        let afresh = crate::MeshGeometry::new(&after);
        assert_eq!(afresh.highest_layer(), 1);
        assert!(afresh.layers_still_right(&after));
        // Four corners of its own for the polygon above, and every
        // material slot still read right.
        let above = |v: &&crate::ColdVertex| v.material >> 6 & 3 == 1;
        assert_eq!(afresh.cold.iter().filter(above).count(), 4);
        assert!(afresh.cold.iter().all(|v| v.slot() == 0));
    }

    /// How long looking through a shape takes beside making its geometry:
    /// a ball, and a flat floor, where every polygon shares one plane.
    #[test]
    #[ignore = "heavy: run with --release --ignored --nocapture"]
    #[allow(clippy::print_stderr)]
    fn how_long_looking_takes() {
        let floor = |n: usize| {
            let mut mesh = Mesh::new();
            let ids: Vec<_> = (0..=n)
                .flat_map(|j| (0..=n).map(move |i| Vec3::new(i as f32, j as f32, 0.0)))
                .map(|p| mesh.add_vertex(p).expect("room"))
                .collect();
            for at in (0..n).flat_map(|j| (0..n).map(move |i| j * (n + 1) + i)) {
                let around = [ids[at], ids[at + 1], ids[at + n + 2], ids[at + n + 1]];
                mesh.add_face(&around).expect("a tile");
            }
            mesh
        };
        for polygons in [2_000, 50_000, 190_000] {
            let ball = mesh::samples::heavy_ball(polygons, 100.0);
            let flat = floor((polygons as f32).sqrt() as usize);
            for (what, mesh) in [("ball", ball), ("floor", flat)] {
                let start = std::time::Instant::now();
                assert_eq!(layers_of(&mesh), None);
                let looking = start.elapsed().as_secs_f64() * 1000.0;
                let start = std::time::Instant::now();
                let _ = crate::MeshGeometry::new(&mesh);
                let all = start.elapsed().as_secs_f64() * 1000.0;
                let count = mesh.face_count();
                eprintln!("{what} of {count}: {looking:.1} ms of {all:.1} ms");
            }
        }
    }

    #[test]
    fn broken_places_are_survived() {
        let mut bad = joined(&[
            (cube(), Vec3::ZERO, Vec3::ONE),
            (cube(), Vec3::ZERO, Vec3::ONE),
        ]);
        let first = bad.vertices().next().expect("a point").0;
        for place in [Vec3::NAN, Vec3::splat(f32::INFINITY), Vec3::splat(1e30)] {
            let _ = bad.set_position(first, place);
            let _ = layers_of(&bad);
        }
    }
}
