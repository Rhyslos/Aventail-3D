//! What a decimated shape keeps at its corners besides the UVs it is
//! reduced by (C7 of the [December 2026 review](../../../../docs/reviews/2026-12-25-whole-app-review.md)):
//! the other UV sets (a lightmap) and vertex colours.
//!
//! A triangle keeps the polygon it came from however its corners move. So
//! each corner takes, of the values the shape had at the point it is now
//! at, the one on the triangle's own side of any split: the one of its own
//! island, nearest what its own polygon's values carried on would be.

use crate::attributes::{AttributeValues, Domain, Value};
use crate::{FaceId, Mesh};
use glam::{Vec2, Vec3, Vec4};

/// Values nearer than this are the same.
const SAME: f32 = 1e-5;

/// One corner layer to carry.
struct Layer {
    /// A UV set's layer name; none for the vertex colours.
    set: Option<String>,
    /// Each corner's value (a UV in the first two numbers).
    values: Vec<Vec4>,
    /// Each polygon slot's island: polygons whose values run on across the
    /// edge between them.
    island: Vec<u32>,
}

/// The layers of a shape, and where its corners were.
pub(super) struct Carried {
    layers: Vec<Layer>,
    /// Each triangle's corners in the shape's list of corners.
    triangles: Vec<[u32; 3]>,
    /// Each point's corners in that list, and where each point's end.
    of_point: Vec<u32>,
    ends: Vec<u32>,
    /// The polygon slot of each corner.
    face_of: Vec<u32>,
}

impl Carried {
    /// What `mesh` has to carry, whose `triangles` are cut from corners of
    /// its list, each corner's point numbered by `point_of`; `None` when
    /// there is nothing.
    pub(super) fn of(
        mesh: &Mesh,
        triangles: Vec<[u32; 3]>,
        point_of: &[u32],
        points: usize,
    ) -> Option<Self> {
        let sets = crate::uv_sets::other_layers(mesh)
            .into_iter()
            .map(|(name, uvs)| {
                let real = |uv: Vec2| if uv.is_finite() { uv } else { Vec2::ZERO };
                let values = uvs.into_iter().map(|uv| real(uv).extend(0.0).extend(0.0));
                (Some(name), values.collect::<Vec<_>>())
            });
        let colours = crate::colours::layer(mesh).map(|c| (None, c));
        let layers: Vec<Layer> = sets
            .chain(colours)
            .map(|(set, values)| Layer {
                island: islands(mesh, &values),
                set,
                values,
            })
            .collect();
        if layers.is_empty() {
            return None;
        }
        let mut ends = vec![0u32; points + 1];
        for p in point_of {
            ends[*p as usize + 1] += 1;
        }
        for i in 1..ends.len() {
            ends[i] += ends[i - 1];
        }
        let mut at = ends.clone();
        let mut of_point = vec![0; point_of.len()];
        for (c, p) in point_of.iter().enumerate() {
            let slot = &mut at[*p as usize];
            of_point[*slot as usize] = c as u32;
            *slot += 1;
        }
        let (starts, _) = mesh.face_layout();
        let face_of = starts
            .windows(2)
            .enumerate()
            .flat_map(|(f, w)| std::iter::repeat_n(f as u32, (w[1] - w[0]) as usize))
            .collect();
        Some(Self {
            layers,
            triangles,
            of_point,
            ends,
            face_of,
        })
    }

    /// Whether another UV set is cut along the edge that corners `k1` of
    /// triangle `t1` and `k2` of `t2` are both at, each as (one end, the
    /// other).
    pub(super) fn split(&self, (t1, k1): (u32, [usize; 2]), (t2, k2): (u32, [usize; 2])) -> bool {
        let corner = |t: u32, k: usize| self.triangles[t as usize][k] as usize;
        self.layers.iter().filter(|l| l.set.is_some()).any(|l| {
            (0..2).any(|e| {
                let (a, b) = (corner(t1, k1[e]), corner(t2, k2[e]));
                l.values[a].distance(l.values[b]) > SAME
            })
        })
    }

    /// Layer `layer`'s value for a corner of triangle `t`, now at point `p`
    /// at `place`; `placed` gives where the shape's corners were.
    fn value(
        &self,
        layer: &Layer,
        (t, p): (u32, u32),
        place: Vec3,
        placed: impl Fn(u32) -> Vec3,
    ) -> Vec4 {
        let own = self.triangles[t as usize];
        let there =
            &self.of_point[self.ends[p as usize] as usize..self.ends[p as usize + 1] as usize];
        // Its own corner, still where it was.
        if let Some(c) = own.iter().find(|c| there.contains(c)) {
            return layer.values[*c as usize];
        }
        let [a, b, c] = own.map(&placed);
        let [x, y, z] = own.map(|c| layer.values[c as usize]);
        let (u, v, w) = (b - a, c - a, place - a);
        let (uu, uv, vv) = (u.dot(u), u.dot(v), v.dot(v));
        let flat = uu * vv - uv * uv;
        let (mut s, mut r) = if flat > 1e-20 {
            let (wu, wv) = (w.dot(u), w.dot(v));
            ((vv * wu - uv * wv) / flat, (uu * wv - uv * wu) / flat)
        } else {
            (0.0, 0.0)
        };
        if layer.set.is_none() {
            // Colours aren't carried on past the polygon.
            s = s.clamp(0.0, 1.0);
            r = r.clamp(0.0, 1.0 - s);
        }
        let carried_on = x + (y - x) * s + (z - x) * r;
        let island = |c: u32| layer.island[self.face_of[c as usize] as usize];
        there
            .iter()
            .filter(|c| island(**c) == island(own[0]))
            .map(|c| layer.values[*c as usize])
            .min_by(|a, b| a.distance(carried_on).total_cmp(&b.distance(carried_on)))
            .unwrap_or(carried_on)
    }

    /// Every layer's value for a corner of triangle `t`, now at point `p`.
    pub(super) fn values(
        &self,
        at: (u32, u32),
        place: Vec3,
        placed: impl Fn(u32) -> Vec3 + Copy,
    ) -> Vec<Vec4> {
        self.layers
            .iter()
            .map(|l| self.value(l, at, place, placed))
            .collect()
    }

    /// Whether two corners' values are the same in every layer.
    pub(super) fn same(a: &[Vec4], b: &[Vec4]) -> bool {
        a.iter().zip(b).all(|(a, b)| a.distance(*b) <= SAME)
    }

    /// Sets the layers of `mesh`: each corner's values, in order.
    pub(super) fn put(&self, mesh: &mut Mesh, corners: &[Vec<Vec4>]) {
        for (i, layer) in self.layers.iter().enumerate() {
            let values = corners.iter().map(|c| c[i]);
            match &layer.set {
                Some(name) => {
                    let _ = mesh.set_attribute_values(
                        name,
                        Domain::Corner,
                        Value::Vec2(Vec2::ZERO),
                        AttributeValues::Vec2(values.map(|v| Vec2::new(v.x, v.y)).collect()),
                    );
                }
                None => crate::colours::set_layer(mesh, values.collect()),
            }
        }
    }
}

/// Each polygon slot's island in one layer: joined across every edge where
/// both ends' values are the same on both sides.
fn islands(mesh: &Mesh, values: &[Vec4]) -> Vec<u32> {
    let mut root: Vec<u32> = (0..mesh.face_slots().len() as u32).collect();
    fn find(root: &mut [u32], mut i: u32) -> u32 {
        while root[i as usize] != i {
            root[i as usize] = root[root[i as usize] as usize];
            i = root[i as usize];
        }
        i
    }
    let topology = mesh.topology();
    let value = |f: FaceId, v| mesh.corner_index(f, v).map(|i| values[i]);
    for edge in topology.edges() {
        let uses = topology.edge_uses(edge);
        let (a, b) = edge.ends();
        for pair in uses.windows(2) {
            let (f, g) = (pair[0].face, pair[1].face);
            let runs_on = [a, b].iter().all(|v| match (value(f, *v), value(g, *v)) {
                (Some(x), Some(y)) => x.distance(y) <= SAME,
                _ => false,
            });
            if runs_on {
                let (x, y) = (find(&mut root, f.get()), find(&mut root, g.get()));
                root[x.max(y) as usize] = x.min(y);
            }
        }
    }
    for i in 0..root.len() as u32 {
        root[i as usize] = find(&mut root, i);
    }
    root
}
