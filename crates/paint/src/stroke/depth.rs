//! What a stroke's camera sees of the shape, to leave hidden texels alone.

use super::View;
use crate::surface::{PaintSurface, PaintTriangle};
use glam::{Mat4, Vec2, Vec3};

/// How deep the shape is at each spot of the screen, seen from a stroke's
/// camera, to leave hidden texels alone. Made once when a stroke begins.
#[derive(Debug, Clone)]
pub struct DepthMap {
    pub(super) width: usize,
    pub(super) height: usize,
    /// Map pixels per screen point.
    scale: f32,
    /// How far along the camera's look the shape is at each spot, in
    /// world units; infinite where there is none.
    depth: Vec<f32>,
    /// For each spot, the farthest depth among it and its neighbours
    /// (infinite if any of them is empty): what [`Self::visible`] tests
    /// against, worked out once (decision 0188).
    pub(super) farthest: Vec<f32>,
    /// How wide one of its spots is in the world: this much for each unit
    /// of distance (0 for a flat view), and this much more.
    spot: (f32, f32),
    /// How far past the view's edges it goes, in points.
    room: Vec2,
}

/// The furthest past its edges a view is looked at, in its own sizes.
const MOST_ROOM: f32 = 2.0;

/// The larger of two depths. (Quicker than `f32::max`, which looks for what
/// isn't a number: there is none here.)
#[inline]
fn farther(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

/// Each spot's largest value among it and its eight neighbours on a
/// `width` × `height` map (an empty spot, infinite, wins): across the
/// rows, then down the columns, on `cores` threads.
fn window_max(values: &[f32], width: usize, height: usize, cores: usize) -> Vec<f32> {
    let mut across = vec![f32::NEG_INFINITY; values.len()];
    let rows = |out: &mut [f32], from: usize| {
        for (out, row) in out.chunks_mut(width).zip(values.chunks(width).skip(from)) {
            out.copy_from_slice(row);
            for (o, v) in out[1..].iter_mut().zip(row) {
                *o = farther(*o, *v);
            }
            for (o, v) in out.iter_mut().zip(&row[1..]) {
                *o = farther(*o, *v);
            }
        }
    };
    in_bands(&mut across, width, height, cores, &rows);
    let mut out = vec![f32::NEG_INFINITY; values.len()];
    let columns = |out: &mut [f32], from: usize| {
        for (y, out) in (from..).zip(out.chunks_mut(width)) {
            for near in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                let row = &across[near * width..(near + 1) * width];
                for (o, v) in out.iter_mut().zip(row) {
                    *o = farther(*o, *v);
                }
            }
        }
    };
    in_bands(&mut out, width, height, cores, &columns);
    out
}

/// Runs `work` over the rows of a `width` × `height` map, shared out over
/// `cores` threads: given its rows and the number of the first.
fn in_bands(
    map: &mut [f32],
    width: usize,
    height: usize,
    cores: usize,
    work: &(dyn Fn(&mut [f32], usize) + Sync),
) {
    let rows = height.div_ceil(cores.max(1)).max(1);
    if rows >= height {
        return work(map, 0);
    }
    std::thread::scope(|scope| {
        for (i, band) in map.chunks_mut(rows * width).enumerate() {
            scope.spawn(move || work(band, i * rows));
        }
    });
}

/// The fewest triangles worth a thread of their own.
const SOME_TRIANGLES: usize = 4096;

/// What `work` makes of each of `parts`, in their order, each on a thread
/// of its own when there are several.
fn each<P: Send, T: Send>(mut parts: Vec<P>, work: &(dyn Fn(P) -> T + Sync)) -> Vec<T> {
    let Some(last) = parts.pop() else {
        return Vec::new();
    };
    std::thread::scope(|scope| {
        let others: Vec<_> = (parts.into_iter())
            .map(|part| scope.spawn(move || work(part)))
            .collect();
        let last = work(last);
        let mut out: Vec<T> = (others.into_iter())
            .map(|thread| match thread.join() {
                Ok(made) => made,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect();
        out.push(last);
        out
    })
}

/// How wide one of `width` spots across `view` is in the world: for each
/// unit of distance, and besides.
fn spot_size(view: &View, width: f32) -> (f32, f32) {
    // Across the whole view, places go from -1 to 1.
    let across = view.view_projection.row(0).truncate().length();
    let size = 2.0 / (across * width.max(1.0)).max(1e-12);
    if view.flat { (0.0, size) } else { (size, 0.0) }
}

/// The widest the depth map is made.
const DEPTH_WIDTH: f32 = 1024.0;

impl DepthMap {
    /// The depth of `surface` placed by `model`, seen through `view`.
    pub fn of(surface: &PaintSurface, model: Mat4, view: &View) -> Self {
        Self::among(surface, model, view, &[])
    }

    /// The depth of `surface` placed by `model`, seen through `view`, with
    /// `others` standing round it: what they hide of it is left alone too
    /// ([decision 0336](../../../docs/decisions/0336-what-stands-in-front-blocks-the-brush.md)).
    pub fn among(
        surface: &PaintSurface,
        model: Mat4,
        view: &View,
        others: &[(&mesh::Mesh, Mat4)],
    ) -> Self {
        let scale = (DEPTH_WIDTH / view.size.x.max(1.0)).min(1.0);
        let width = ((view.size.x * scale).ceil() as usize).clamp(1, 4096);
        let height = ((view.size.y * scale).ceil() as usize).clamp(1, 4096);
        let mut map = Self {
            width,
            height,
            scale,
            depth: vec![f32::INFINITY; width * height],
            farthest: Vec::new(),
            spot: spot_size(view, width as f32),
            room: Vec2::ZERO,
        };
        // Where everything lies on the map first, then the map itself, over
        // the processor's cores (the painter's review, R9: a stroke's first
        // frame on a dense shape took a quarter of a second).
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        // Where the shape shows, and how far away it reaches.
        let whole = Vec2::new(width as f32 - 1.0, height as f32 - 1.0);
        let mut shows = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        let mut deepest = f32::NEG_INFINITY;
        let triangles = surface.triangles();
        let some = triangles.len().div_ceil(cores).max(SOME_TRIANGLES);
        let mut placed: Vec<Vec<Placed>> = Vec::new();
        for (list, (lo, hi), deep) in each(triangles.chunks(some).collect(), &|part| {
            map.own(part, model, view, whole)
        }) {
            placed.push(list);
            shows = (shows.0.min(lo), shows.1.max(hi));
            deepest = deepest.max(deep);
        }
        let shows = ((shows.0 - 2.0).max(Vec2::ZERO), (shows.1 + 2.0).min(whole));
        if shows.0.cmple(shows.1).all() {
            // (The objects shared out so that each core has as many.)
            let shares = (0..cores.min(others.len()))
                .map(|core| others.iter().skip(core).step_by(cores))
                .collect();
            placed.extend(each(shares, &|share| {
                let mut placed = Vec::new();
                for (mesh, model) in share {
                    map.stand(mesh, *model, view, (shows, deepest), &mut placed);
                }
                placed
            }));
        }
        let flat = view.flat;
        let mut depth = std::mem::take(&mut map.depth);
        in_bands(&mut depth, width, height, cores, &|band, first| {
            let all = placed.iter().flatten();
            all.for_each(|t| t.fill(band, (first, width), flat));
        });
        map.farthest = window_max(&depth, width, height, cores);
        map.depth = depth;
        map
    }

    /// [`Self::among`], going on past the view's edges where what is painted
    /// between the places `lo` and `hi` on it does: a line from a place
    /// that has left the view is hidden by what stands there as well.
    pub fn reaching(
        surface: &PaintSurface,
        model: Mat4,
        view: &View,
        others: &[(&mesh::Mesh, Mat4)],
        (lo, hi): (Vec2, Vec2),
    ) -> Self {
        let room = Self::room_for(view, (lo, hi));
        Self {
            room,
            ..Self::among(surface, model, &view.with_room(room), others)
        }
    }

    /// How far past `view`'s edges a map for what is painted between `lo`
    /// and `hi` goes, in steps, so that it is rarely made anew.
    pub fn room_for(view: &View, (lo, hi): (Vec2, Vec2)) -> Vec2 {
        const STEP: f32 = 256.0;
        let past = (-lo).max(hi - view.size).max(Vec2::ZERO);
        let past = if past.is_finite() { past } else { Vec2::ZERO };
        ((past / STEP).ceil() * STEP).min(view.size * MOST_ROOM)
    }

    /// Some of the painted shape's own triangles on the map, the box of
    /// spots they lie in and how far away they reach.
    fn own(
        &self,
        triangles: &[PaintTriangle],
        model: Mat4,
        view: &View,
        whole: Vec2,
    ) -> (Vec<Placed>, (Vec2, Vec2), f32) {
        let mut placed = Vec::with_capacity(triangles.len());
        let mut shows = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
        let mut deepest = f32::NEG_INFINITY;
        for t in triangles {
            let world = t.points.map(|p| model.transform_point3(p));
            let Some(corners) = self.corners(view, world) else {
                continue;
            };
            for (at, distance) in corners {
                shows = (shows.0.min(at), shows.1.max(at));
                deepest = deepest.max(distance);
            }
            placed.extend(Placed::of(corners, (Vec2::ZERO, whole)));
        }
        (placed, shows, deepest)
    }

    /// Whether [`Self::visible`] holds everywhere from `lo` to `hi` on screen
    /// up to `distance` away. No for a box of many spots: it is asked of
    /// small ones.
    pub(super) fn sees_all(&self, (lo, hi): (Vec2, Vec2), distance: f32) -> bool {
        let spots = |p: Vec2| ((p + self.room) * self.scale).floor();
        let (lo, hi) = (spots(lo), spots(hi));
        let size = Vec2::new(self.width as f32, self.height as f32);
        let on_it = lo.cmpge(Vec2::ZERO).all() && hi.cmplt(size).all();
        if !on_it || (hi - lo).max_element() > 40.0 || distance.is_nan() {
            return false;
        }
        let slack = self.spot.0 * distance.abs() + self.spot.1;
        let (from, to) = (lo.x as usize, hi.x as usize);
        (lo.y as usize..=hi.y as usize).all(|y| {
            let row = &self.farthest[y * self.width + from..=y * self.width + to];
            row.iter().all(|far| distance <= *far + slack)
        })
    }

    /// A triangle's corners on the map with their distances; `None` when
    /// one is behind the camera.
    fn corners(&self, view: &View, world: [Vec3; 3]) -> Option<[(Vec2, f32); 3]> {
        let mut out = [(Vec2::ZERO, 0.0f32); 3];
        for (out, p) in out.iter_mut().zip(world) {
            let (at, _) = view.screen(p)?;
            *out = (at * self.scale, view.distance(p));
        }
        Some(out)
    }

    /// Stands `mesh`, placed by `model`, on the map too: only the part of
    /// it from spot `shows.0` to `shows.1`, and only if any of it is nearer
    /// than `deepest`.
    fn stand(
        &self,
        mesh: &mesh::Mesh,
        model: Mat4,
        view: &View,
        (shows, deepest): ((Vec2, Vec2), f32),
        placed: &mut Vec<Placed>,
    ) {
        let Some(bounds) = mesh.bounds() else {
            return;
        };
        let box_corners = bounds.corners().map(|p| model.transform_point3(p));
        if box_corners.iter().all(|p| view.distance(*p) > deepest) {
            return;
        }
        // Off to one side of where the shape shows. (Reaching behind the
        // camera, it could be anywhere.)
        let on_map = box_corners.map(|p| view.screen(p).map(|(at, _)| at * self.scale));
        if on_map.iter().all(Option::is_some) {
            let mut around = (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY));
            for at in on_map.into_iter().flatten() {
                around = (around.0.min(at), around.1.max(at));
            }
            if around.0.cmpgt(shows.1).any() || around.1.cmplt(shows.0).any() {
                return;
            }
        }
        // Each point is worked out once: shapes share them between polygons.
        let mut points: Vec<Option<(Vec2, f32)>> = Vec::new();
        for (v, p) in mesh.vertices() {
            let at = v.get() as usize;
            points.resize(points.len().max(at + 1), None);
            let world = model.transform_point3(p);
            points[at] = view
                .screen(world)
                .map(|(spot, _)| (spot * self.scale, view.distance(world)));
        }
        let point = |v: mesh::VertexId| points.get(v.get() as usize).copied().flatten();
        for (_, list) in mesh.faces() {
            mesh::face_triangles(mesh, list, |t| {
                if let [Some(a), Some(b), Some(c)] = t.map(|i| point(list[i])) {
                    placed.extend(Placed::of([a, b, c], shows));
                }
            });
        }
    }

    /// The farthest depth of spot (`x`, `y`) and its neighbours on the
    /// map; infinite if any is empty, and minus infinity off the map.
    pub(super) fn farthest_around(&self, x: i64, y: i64) -> f32 {
        let mut farthest = f32::NEG_INFINITY;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (x, y) = (x + dx, y + dy);
                if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
                    continue;
                }
                let d = self.depth[y as usize * self.width + x as usize];
                if !d.is_finite() {
                    return f32::INFINITY;
                }
                farthest = farthest.max(d);
            }
        }
        farthest
    }

    /// Whether a point at `screen` (in points) and `distance` along the
    /// camera's look ([`View::distance`]) is the nearest thing there, give
    /// or take one of the map's spots, as wide as it is in the world
    /// there: a distance on the model, so a part a little behind another
    /// is left alone however far away the camera is, and in flat views.
    pub fn visible(&self, screen: Vec2, distance: f32) -> bool {
        let p = (screen + self.room) * self.scale;
        let (cx, cy) = (p.x.floor() as i64, p.y.floor() as i64);
        // The farthest of the neighbouring spots: the map is coarser than
        // the texels, so edges are given the benefit of the doubt. Just
        // off the map, its edge spots still count.
        let inside = cx >= 0 && cy >= 0 && cx < self.width as i64 && cy < self.height as i64;
        let farthest = if inside {
            self.farthest[cy as usize * self.width + cx as usize]
        } else {
            self.farthest_around(cx, cy)
        };
        let slack = self.spot.0 * distance.abs() + self.spot.1;
        !farthest.is_finite() || distance <= farthest + slack + distance.abs() * 1e-5
    }
}

/// A triangle's place on the map: a corner's spot and how each corner's
/// weight changes across and down, its distances, and the box of spots.
#[derive(Debug, Clone, Copy)]
struct Placed {
    /// Each corner's weight at a spot: across, down, and at the first.
    weights: [Vec3; 3],
    distances: [f32; 3],
    lo: (usize, usize),
    hi: (usize, usize),
}

/// How far past its edges a triangle counts, as a share of itself: only a
/// hair, so none slips between two. More, and a big triangle hides a strip
/// of the one beside it.
const HAIR: f32 = 1e-4;

impl Placed {
    /// The triangle with its corners at those spots and distances, as far
    /// as it lies `within` two spots; `None` when none of it does.
    fn of(corners: [(Vec2, f32); 3], within: (Vec2, Vec2)) -> Option<Self> {
        let [a, b, c] = corners.map(|c| c.0);
        let lo = a.min(b).min(c).max(within.0);
        let hi = a.max(b).max(c).min(within.1);
        if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
            return None;
        }
        // The weights as sums of the spot's middle, as `barycentric` has
        // them.
        let (u, v) = (b - a, c - a);
        let area = u.perp_dot(v);
        if area.abs() < 1e-14 {
            return None;
        }
        // (From the middle of spot 0, 0.)
        let from = Vec2::splat(0.5) - a;
        let second = Vec3::new(v.y, -v.x, from.perp_dot(v)) / area;
        let third = Vec3::new(-u.y, u.x, u.perp_dot(from)) / area;
        let first = Vec3::Z - second - third;
        let spot = |p: Vec2| (p.x as usize, p.y as usize);
        Some(Self {
            weights: [first, second, third],
            distances: corners.map(|c| c.1),
            lo: spot(lo.floor()),
            hi: spot(hi.ceil()),
        })
    }

    /// Puts it on `band`, rows of a map `width` spots across from row
    /// `first` on, where it is nearer than what is there.
    fn fill(&self, band: &mut [f32], (first, width): (usize, usize), flat: bool) {
        let rows = band.len() / width.max(1);
        let from = self.lo.1.max(first);
        let to = self.hi.1.min((first + rows).saturating_sub(1));
        let right = self.hi.0.min(width - 1);
        if from > to || self.lo.0 > right {
            return;
        }
        // On screen, one over the distance changes evenly across a triangle
        // (in a flat view the distance itself does).
        let far = |d: f32| if flat { d } else { 1.0 / d };
        let even = self.weights[0] * far(self.distances[0])
            + self.weights[1] * far(self.distances[1])
            + self.weights[2] * far(self.distances[2]);
        for y in from..=to {
            let down = y as f32;
            // The spots of the row where no weight is below nothing.
            let (mut lo, mut hi) = (self.lo.0 as f32, right as f32);
            for w in &self.weights {
                let rest = w.y * down + w.z + HAIR;
                if w.x > 0.0 {
                    lo = lo.max(-rest / w.x);
                } else if w.x < 0.0 {
                    hi = hi.min(-rest / w.x);
                } else if rest < 0.0 {
                    hi = -1.0;
                }
            }
            if lo.is_nan() || hi.is_nan() || lo > hi {
                continue;
            }
            let (lo, hi) = (lo.ceil() as usize, hi.floor() as usize);
            let at = (y - first) * width;
            let Some(row) = band
                .get_mut(at + lo..=at + hi.min(right))
                .filter(|_| lo <= hi)
            else {
                continue;
            };
            let start = even.y * down + even.z;
            for (x, there) in (lo..).zip(row) {
                let sum = even.x * x as f32 + start;
                let z = if flat { sum } else { 1.0 / sum };
                if z < *there {
                    *there = z;
                }
            }
        }
    }
}
