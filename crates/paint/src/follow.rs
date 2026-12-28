//! Paint that follows the model ([decision 0189](../../../docs/decisions/0189-paint-follows-the-model.md)):
//! when modelling or UV work changes where a shape's polygons lie on the
//! texture, the paint moves with them.
//!
//! The texture is painted through the UVs, so paint belongs to the
//! polygons. After a change, every triangle whose UVs moved (or that is
//! new) takes its texels from where the same place on the shape was
//! before:
//! - a triangle of a polygon that is still there, cut into as many
//!   triangles as before with the same corner points, takes them from the
//!   same triangle of that polygon, point for point: the paint stays on
//!   the polygon however its UVs moved or the polygon was reshaped;
//! - any other (a new polygon, or one cut differently) takes them from
//!   the nearest point of the shape as it was.
//!
//! Texels of triangles whose UVs didn't change are left exactly as they
//! are, so paint doesn't soften edit after edit.

use crate::coverage::Coverage;
use crate::image::{Image, TILE, TILE_BYTES};
use crate::reading::{Place, average, covered_by, sample};
use crate::set::{Content, Layer, TextureSet};
use crate::surface::{PaintSurface, PaintTriangle, barycentric, tile_shifts};
use glam::{Vec2, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// One object's shape as the paint lies on it: its id, its surface, and
/// which of its material slots use the texture set.
#[derive(Debug, Clone, Copy)]
pub struct Shape<'a> {
    /// The object's id (any number that stays the same for the object).
    pub id: u64,
    /// Its shape.
    pub surface: &'a PaintSurface,
    /// Its slots whose material owns the texture set.
    pub slots: &'a [u32],
}

/// A number standing for where `shapes`' polygons lie on the texture:
/// the same when nothing that matters to the paint changed.
pub fn layout_key(shapes: &[Shape<'_>]) -> u64 {
    // FNV-1a: small, and the same on every run.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |value: u64| {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    for shape in shapes {
        add(shape.id);
        for t in shape.surface.triangles() {
            if !shape.slots.contains(&t.slot) {
                continue;
            }
            add(u64::from(t.face));
            for uv in t.uvs {
                add(u64::from(uv.x.to_bits()) << 32 | u64::from(uv.y.to_bits()));
            }
        }
    }
    hash
}

/// How far outside a triangle (in texels) its texels still reach, as
/// when painting, so seams stay covered.
const EDGE_REACH: f32 = 0.75;

/// What couldn't be kept when paint moved ([`follow_noting`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unkept {
    /// How many texels two polygons with different paint both want, since
    /// they lie over each other now: they show one's paint on both.
    pub shared: usize,
    /// How big the moved polygons are on the texture next to what they were,
    /// along a side: under 1 they have fewer texels, so fine paint on them
    /// is softer.
    pub scale: f32,
}

impl Default for Unkept {
    fn default() -> Self {
        Self {
            shared: 0,
            scale: 1.0,
        }
    }
}

/// `set` with its paint moved from `before` to `after` (the same
/// objects' shapes before and after a change), or `None` when no
/// triangle's UVs changed. Every paint layer and mask moves; fill layers
/// and the strokes kept with layers stay as they are.
///
/// Worked out one tile of the texture at a time, on every core, watched
/// ([`mesh::watch`]): `None` too once it is asked to stop.
pub fn follow(set: &TextureSet, before: &[Shape<'_>], after: &[Shape<'_>]) -> Option<TextureSet> {
    follow_noting(set, before, after).map(|(set, _)| set)
}

/// [`follow`], with what couldn't be kept.
pub fn follow_noting(
    set: &TextureSet,
    before: &[Shape<'_>],
    after: &[Shape<'_>],
) -> Option<(TextureSet, Unkept)> {
    let (moves, stays) = moves(set.size, before, after);
    if moves.is_empty() {
        return None;
    }
    // Read only where the pieces lay.
    let cover = covered_by(before, set.size);
    // Empty images stay empty: only the others are worked out.
    let old: Vec<&Image> = images(&set.layers)
        .into_iter()
        .filter(|image| !image.is_empty())
        .collect();
    let across = crate::image::tiles_across(set.size);
    let by_tile = on_tiles(across, moves.iter().map(|m| &m.reach));
    let staying = on_tiles(across, stays.iter());
    // Only the tiles a moved triangle's box touches.
    let touched: Vec<usize> = (0..by_tile.len())
        .filter(|i| !by_tile[*i].is_empty())
        .collect();
    mesh::watch::expect(touched.len());
    let tiles = mesh::watch::each(touched.len(), 2, |i| {
        let index = touched[i];
        let stay = staying[index].iter().map(|i| &stays[*i as usize]);
        move_tile(
            (&old, cover.as_ref()),
            set.size,
            index,
            &by_tile[index],
            &moves,
            stay,
        )
    })?;
    let mut moved = false;
    let mut unkept = Unkept {
        shared: tiles.iter().map(|t| t.shared).sum(),
        scale: scale_of(&moves),
    };
    if !unkept.scale.is_finite() {
        unkept.scale = 1.0;
    }
    let mut out = set.clone();
    let mut new: Vec<&mut Image> = images_mut(&mut out.layers)
        .into_iter()
        .filter(|image| !image.is_empty())
        .collect();
    for (index, tile) in touched.into_iter().zip(tiles) {
        moved |= tile.any;
        for (image, pixels) in new.iter_mut().zip(tile.pixels) {
            if let Some(pixels) = pixels {
                image.set_tile(index, Some(Arc::new(pixels)));
            }
        }
    }
    drop(new);
    lay_touches(&mut out.layers);
    moved.then_some((out, unkept))
}

/// Which of `list` reach each tile of a texture `across` tiles across.
fn on_tiles<'a>(across: u32, list: impl Iterator<Item = &'a Reach>) -> Vec<Vec<u32>> {
    let mut by_tile: Vec<Vec<u32>> = vec![Vec::new(); (across * across) as usize];
    for (i, m) in list.enumerate() {
        let tiles = |at: u32| (at / TILE).min(across - 1);
        for y in tiles(m.lo.1)..=tiles(m.hi.1) {
            for x in tiles(m.lo.0)..=tiles(m.hi.0) {
                by_tile[(y * across + x) as usize].push(i as u32);
            }
        }
    }
    by_tile
}

/// How big the polygons moved are next to what they were, along a side.
fn scale_of(moves: &[Move<'_>]) -> f32 {
    let area = |uvs: &[Vec2; 3]| f64::from((uvs[1] - uvs[0]).perp_dot(uvs[2] - uvs[0])).abs();
    let (mut was, mut now) = (0.0, 0.0);
    for m in moves {
        if let Some(same) = m.same {
            was += area(&same.uvs);
            now += area(&m.triangle.uvs);
        }
    }
    if was > 0.0 {
        (now / was).sqrt() as f32
    } else {
        1.0
    }
}

/// A triangle where it lies on the texture.
struct Reach {
    /// Its corners on the texture, in texels.
    texel: [Vec2; 3],
    edges: [(Vec2, Vec2); 3],
    /// The texels it may reach: the first and last column and row.
    lo: (u32, u32),
    hi: (u32, u32),
}

/// A triangle whose texels are taken from elsewhere on the texture.
struct Move<'a> {
    triangle: &'a PaintTriangle,
    reach: Reach,
    /// The same triangle of the same polygon before, if it was there.
    same: Option<&'a PaintTriangle>,
    /// The shape before.
    was: Shape<'a>,
    /// How many samples each texel takes, each way.
    across: usize,
}

/// Every triangle of `after` whose UVs changed since `before`, in the
/// order they are laid on the texture (where the edges of two reach the
/// same texel, the later one fills it), and those that stay where they
/// were.
fn moves<'a>(size: u32, before: &[Shape<'a>], after: &[Shape<'a>]) -> (Vec<Move<'a>>, Vec<Reach>) {
    let mut out = Vec::new();
    let mut stays = Vec::new();
    for shape in after {
        let side = size as f32;
        // Where the texture repeats, each part of it on its own square.
        let reaches = |t: &PaintTriangle| {
            let texel = t.uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
            let shifts = tile_shifts(&texel, side).into_iter();
            shifts
                .filter_map(|shift| Reach::of(size, texel.map(|p| p + shift)))
                .collect::<Vec<_>>()
        };
        let Some(was) = before.iter().find(|b| b.id == shape.id) else {
            let mine = shape.surface.triangles().iter();
            let mine = mine.filter(|t| shape.slots.contains(&t.slot));
            stays.extend(mine.flat_map(reaches));
            continue;
        };
        let old = by_face(was);
        let now = by_face(shape);
        // Each triangle's place among its polygon's.
        let mut seen: HashMap<u32, usize> = HashMap::new();
        for t in shape.surface.triangles() {
            if !shape.slots.contains(&t.slot) {
                continue;
            }
            let k = seen.entry(t.face).or_default();
            let at = *k;
            *k += 1;
            // The same triangle of the same polygon: its corners are the
            // same points too. A new polygon with an old one's number (a
            // shape made afresh, by Subdivide say) takes its paint from the
            // nearest place instead.
            let same = old
                .get(&t.face)
                .filter(|o| now.get(&t.face).is_some_and(|n| n.len() == o.len()))
                .and_then(|o| o.get(at))
                .map(|&i| &was.surface.triangles()[i])
                .filter(|o| o.corners == t.corners);
            if same.is_some_and(|o| o.uvs == t.uvs) {
                stays.extend(reaches(t));
            } else {
                let reaches = reaches(t).into_iter();
                out.extend(reaches.map(|reach| Move::of(t, reach, same, *was)));
            }
        }
    }
    (out, stays)
}

/// `shape`'s triangles of each polygon, in order.
fn by_face(shape: &Shape<'_>) -> HashMap<u32, Vec<usize>> {
    let mut out: HashMap<u32, Vec<usize>> = HashMap::new();
    for (i, t) in shape.surface.triangles().iter().enumerate() {
        if shape.slots.contains(&t.slot) {
            out.entry(t.face).or_default().push(i);
        }
    }
    out
}

impl Reach {
    /// A triangle with its corners at `texel`; `None` when that lies off
    /// the texture.
    fn of(size: u32, texel: [Vec2; 3]) -> Option<Self> {
        let size = size as f32;
        let lo = (texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH)).max(Vec2::ZERO);
        let hi = (texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH))
            .min(Vec2::splat(size - 1.0));
        if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
            return None;
        }
        Some(Self {
            texel,
            edges: edge_lines(&texel),
            lo: (lo.x.floor() as u32, lo.y.floor() as u32),
            hi: (hi.x.ceil() as u32, hi.y.ceil() as u32),
        })
    }

    /// Whether the triangle reaches the texel whose middle is `p`.
    fn covers(&self, p: Vec2) -> bool {
        self.inside(p, -EDGE_REACH)
    }

    /// Whether `p` lies at least `by` texels inside it.
    fn inside(&self, p: Vec2, by: f32) -> bool {
        self.edges
            .iter()
            .all(|(on, inside)| (p - *on).dot(*inside) >= by)
    }
}

impl<'a> Move<'a> {
    fn of(
        triangle: &'a PaintTriangle,
        reach: Reach,
        same: Option<&'a PaintTriangle>,
        was: Shape<'a>,
    ) -> Self {
        // A polygon made smaller on the texture (packed tighter) covers
        // more old texels with each new one: those are averaged over, a few
        // samples across each way, rather than one picked.
        let across = same.map_or(1, |o| {
            let area = |uvs: &[Vec2; 3]| ((uvs[1] - uvs[0]).perp_dot(uvs[2] - uvs[0])).abs();
            let shrink = (area(&o.uvs) / area(&triangle.uvs).max(1e-12)).sqrt();
            if shrink.is_finite() {
                (shrink.ceil() as usize).clamp(1, MAX_SAMPLES_ACROSS)
            } else {
                1
            }
        });
        Self {
            triangle,
            reach,
            same,
            was,
            across,
        }
    }
}

/// How far inside two triangles (in texels) a texel lies before it is both
/// theirs: further than any two that only share an edge have in common.
const BOTH: f32 = 0.6;

/// How different two colours of a texel may be, by their paint, before
/// they are different paint: moving it rounds and smooths a little.
const ALIKE: i32 = 12;

/// Whether `a` and `b` are different paint.
fn unlike(a: [u8; 4], b: [u8; 4]) -> bool {
    let laid = |p: [u8; 4], c: usize| i32::from(p[c]) * i32::from(p[3]) / 255;
    (i32::from(a[3]) - i32::from(b[3])).abs() > ALIKE
        || (0..3).any(|c| (laid(a, c) - laid(b, c)).abs() > ALIKE)
}

/// Texels are looked up on the old shape this many each way at once.
const BLOCK: u32 = 8;

/// One tile of the texture with the triangles over it moved.
struct Moved {
    /// Whether any texel was filled.
    any: bool,
    /// How many texels two polygons want different paint on.
    shared: usize,
    /// Each image's pixels in the tile, where they changed.
    pixels: Vec<Option<Vec<u8>>>,
}

/// Fills the texels of tile `index` that the triangles `which` of `moves`
/// reach, in every image, from where they were in `old` (of which the pieces
/// covered `cover`). `stays` are the triangles over it that didn't move.
fn move_tile<'a>(
    (old, cover): (&[&Image], Option<&Coverage>),
    size: u32,
    index: usize,
    which: &[u32],
    moves: &[Move<'_>],
    stays: impl Iterator<Item = &'a Reach>,
) -> Moved {
    let mut out = Moved {
        any: false,
        shared: 0,
        pixels: vec![None; old.len()],
    };
    let across = crate::image::tiles_across(size) as usize;
    let corner = (
        (index % across) as u32 * TILE,
        (index / across) as u32 * TILE,
    );
    let last = (
        (corner.0 + TILE - 1).min(size - 1),
        (corner.1 + TILE - 1).min(size - 1),
    );
    let middle = |x: u32, y: u32| Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
    // The texels well inside a triangle already.
    let mut taken = [false; (TILE * TILE) as usize];
    for reach in stays {
        for y in reach.lo.1.max(corner.1)..=reach.hi.1.min(last.1) {
            for x in reach.lo.0.max(corner.0)..=reach.hi.0.min(last.0) {
                if reach.inside(middle(x, y), BOTH) {
                    taken[((y - corner.1) * TILE + (x - corner.0)) as usize] = true;
                }
            }
        }
    }
    let mut fill = |x: u32, y: u32, places: &[Place], reach: &Reach| {
        out.any = true;
        let at = (((y - corner.1) * TILE + (x - corner.0)) * 4) as usize;
        let well_inside = reach.inside(middle(x, y), BOTH);
        let both = well_inside && std::mem::replace(&mut taken[at / 4], true);
        let mut differs = false;
        for (image, pixels) in old.iter().zip(&mut out.pixels) {
            let colour = average(places.iter().map(|at| sample(image, at, cover)));
            let was = match pixels {
                Some(pixels) => [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]],
                None => image.pixel(x, y),
            };
            differs |= both && unlike(was, colour);
            if was != colour {
                pixels.get_or_insert_with(|| {
                    image
                        .tile(index)
                        .map_or_else(|| vec![0; TILE_BYTES], |tile| tile.to_vec())
                })[at..at + 4]
                    .copy_from_slice(&colour);
            }
        }
        out.shared += usize::from(differs);
    };
    let mut found = Vec::new();
    let mut texels: Vec<(u32, u32)> = Vec::new();
    let mut points: Vec<Vec3> = Vec::new();
    for m in which.iter().map(|&i| &moves[i as usize]) {
        let reach = &m.reach;
        let (x0, y0) = (reach.lo.0.max(corner.0), reach.lo.1.max(corner.1));
        let (x1, y1) = (reach.hi.0.min(last.0), reach.hi.1.min(last.1));
        if let Some(same) = m.same {
            let nowhere = Place::inside(Vec2::ZERO, size);
            let mut places = [nowhere; MAX_SAMPLES_ACROSS * MAX_SAMPLES_ACROSS];
            let step = 1.0 / m.across as f32;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    if !reach.covers(middle(x, y)) {
                        continue;
                    }
                    let mut count = 0;
                    for k in 0..m.across * m.across {
                        let sub = if m.across == 1 {
                            middle(x, y)
                        } else {
                            Vec2::new(
                                x as f32 + ((k % m.across) as f32 + 0.5) * step,
                                y as f32 + ((k / m.across) as f32 + 0.5) * step,
                            )
                        };
                        if let Some(w) = barycentric(sub, reach.texel) {
                            places[count] = Place::on(&same.uvs, clamp_weights(w), size as f32);
                            count += 1;
                        }
                    }
                    if count > 0 {
                        fill(x, y, &places[..count], reach);
                    }
                }
            }
            continue;
        }
        // The nearest place on the shape as it was, a block of texels at a
        // time.
        let mut by = y0;
        while by <= y1 {
            let mut bx = x0;
            let bottom = (by - by % BLOCK + BLOCK - 1).min(y1);
            while bx <= x1 {
                let right = (bx - bx % BLOCK + BLOCK - 1).min(x1);
                texels.clear();
                points.clear();
                for y in by..=bottom {
                    for x in bx..=right {
                        if let Some(w) = Some(middle(x, y))
                            .filter(|p| reach.covers(*p))
                            .and_then(|p| barycentric(p, reach.texel))
                        {
                            let (w, p) = (clamp_weights(w), &m.triangle.points);
                            texels.push((x, y));
                            points.push(p[0] * w[0] + p[1] * w[1] + p[2] * w[2]);
                        }
                    }
                }
                m.was
                    .surface
                    .closest_to_each(&points, m.was.slots, &mut found);
                for (&(x, y), found) in texels.iter().zip(&found) {
                    if let Some((i, v)) = found {
                        let uvs = &m.was.surface.triangles()[*i].uvs;
                        fill(x, y, &[Place::on(uvs, *v, size as f32)], reach);
                    }
                }
                bx = right + 1;
            }
            by = bottom + 1;
        }
    }
    out
}

/// The most samples taken across a texel each way, when a polygon was
/// made smaller on the texture.
const MAX_SAMPLES_ACROSS: usize = 4;

/// Every paint layer's and mask's image in `layers`, groups included, in
/// a set order.
pub(crate) fn images(layers: &[Layer]) -> Vec<&Image> {
    let mut out = Vec::new();
    for layer in layers {
        match &layer.content {
            Content::Paint(image) => out.push(image),
            Content::Group(children) => out.extend(images(children)),
            Content::Fill(_) | Content::Change(_) => {}
        }
        if let Some(mask) = &layer.mask {
            // (A touched-up smart mask's own image is made from these two.)
            match &mask.touch {
                Some(touch) => out.extend([&touch.made, &touch.painted]),
                None => out.push(&mask.image),
            }
        }
        // The realism channels' paint moves with the colour's (decision
        // 0207).
        out.extend(layer.channels.images());
    }
    out
}

/// [`images`], to change, in the same order. [`lay_touches`] once they are.
pub(crate) fn images_mut(layers: &mut [Layer]) -> Vec<&mut Image> {
    let mut out = Vec::new();
    for layer in layers {
        let Layer {
            content,
            mask,
            channels,
            ..
        } = layer;
        match content {
            Content::Paint(image) => out.push(image),
            Content::Group(children) => out.extend(images_mut(children)),
            Content::Fill(_) | Content::Change(_) => {}
        }
        if let Some(mask) = mask {
            match &mut mask.touch {
                Some(touch) => out.extend([&mut touch.made, &mut touch.painted]),
                None => out.push(&mut mask.image),
            }
        }
        out.extend(channels.images_mut());
    }
    out
}

/// Has each touched-up smart mask in `layers` show its two halves as they
/// are now.
pub(crate) fn lay_touches(layers: &mut [Layer]) {
    for layer in layers {
        if let Some(mask) = &mut layer.mask
            && let Some(touch) = &mask.touch
        {
            mask.image = touch.shown();
        }
        if let Content::Group(children) = &mut layer.content {
            lay_touches(children);
        }
    }
}

fn edge_lines(t: &[Vec2; 3]) -> [(Vec2, Vec2); 3] {
    let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
    let sign = if area >= 0.0 { 1.0 } else { -1.0 };
    [(0, 1), (1, 2), (2, 0)].map(|(a, b)| {
        let e = t[b] - t[a];
        (t[a], Vec2::new(-e.y, e.x).normalize_or_zero() * sign)
    })
}

fn clamp_weights(w: [f32; 3]) -> [f32; 3] {
    let w = w.map(|v| v.max(0.0));
    let sum = w[0] + w[1] + w[2];
    if sum <= 0.0 {
        return [1.0 / 3.0; 3];
    }
    w.map(|v| v / sum)
}

#[cfg(test)]
mod same_tests;
#[cfg(test)]
mod tests;
