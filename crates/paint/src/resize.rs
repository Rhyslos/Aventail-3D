//! Changing a texture set's size ([decision 0191](../../../docs/decisions/0191-texture-size-without-blur.md)):
//! layers painted only with the brush and the polygon fill are painted
//! again at the new size from their kept strokes, crisp; anything else
//! is resized as a picture (averaged when smaller, smoothly enlarged when
//! bigger).
//!
//! Where a layer can be painted again is found out by doing it: its
//! strokes are painted again at the old size first, and only where that
//! comes out as the layer is now (nothing hid the paint, nothing was
//! moved, merged or blurred since) are they trusted at the new size. The
//! rest of the layer is resized as a picture, texel by texel, so a resize
//! never shows what wasn't there ([decision 0335](../../../docs/decisions/0335-paint-is-never-lost.md)).

use crate::brush::{Brush, BrushKind};
use crate::coverage::Coverage;
use crate::fill::FillBy;
use crate::follow::Shape;
use crate::image::{Image, TILE, TILE_BYTES};
use crate::reading::{Place, average, covered_by, sample};
use crate::set::{Content, FigureRecord, FillRecord, Layer, StrokeRecord, TextureSet};
use crate::stroke::{Dab, DabJob, DepthMap, FigureOn, StrokeCanvas, Target, View, paint_figure};
use crate::tip_picture::TipPicture;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// `set` at `size` pixels across, painted on `shapes` (the objects using
/// its material): each paint layer and mask painted again from its strokes
/// where that gives what it shows now, and resized as a picture elsewhere.
/// `None` for a size out of range.
pub fn resized(set: &TextureSet, size: u32, shapes: &[Shape<'_>]) -> Option<TextureSet> {
    // Each part named: a new one can't be left behind (the glow's
    // brightness was, until the December 2026 review).
    let TextureSet {
        size: was,
        layers,
        realism,
        glow_strength,
        repeats,
    } = set;
    let empty = TextureSet::new(size)?;
    let to = To {
        size: empty.size,
        shapes,
        cover: covered_by(shapes, *was),
    };
    // Each stroke is painted twice: at the old size and at the new.
    mesh::watch::expect(layers.iter().map(strokes_on).sum::<usize>() * 2);
    Some(TextureSet {
        size: empty.size,
        layers: layers
            .iter()
            .map(|layer| to.layer(layer))
            .collect::<Option<Vec<_>>>()?,
        realism: *realism,
        glow_strength: *glow_strength,
        repeats: *repeats,
    })
}

/// How many strokes `layer` and what is in it keep.
fn strokes_on(layer: &Layer) -> usize {
    let mask = layer.mask.as_ref().map_or(0, |m| m.strokes.len());
    let children = layer.children().into_iter().flatten().map(strokes_on);
    layer.strokes.len() + mask + children.sum::<usize>()
}

/// What a set is resized to, and what it lies on.
struct To<'a> {
    size: u32,
    shapes: &'a [Shape<'a>],
    /// What the shapes' pieces cover, at the old size.
    cover: Option<Coverage>,
}

impl To<'_> {
    fn layer(&self, layer: &Layer) -> Option<Layer> {
        let mut out = layer.clone();
        match &layer.content {
            Content::Paint(image) => {
                out.content = Content::Paint(self.image(image, &layer.strokes)?);
            }
            Content::Group(children) => {
                let children = children.iter().map(|c| self.layer(c));
                out.content = Content::Group(children.collect::<Option<Vec<_>>>()?);
            }
            Content::Fill(_) | Content::Change(_) => {}
        }
        if let (Some(mask), Some(was)) = (&mut out.mask, &layer.mask) {
            if let Some(touch) = &was.touch {
                let touch = crate::Touch {
                    made: self.image(&touch.made, &[])?,
                    painted: self.image(&touch.painted, &was.strokes)?,
                };
                mask.image = touch.shown();
                mask.touch = Some(touch);
            } else {
                mask.image = self.image(&was.image, &was.strokes)?;
            }
        }
        // Realism channels are resized as pictures (decision 0207).
        for image in out.channels.images_mut() {
            if image.size() != self.size {
                *image = self.image(image, &[])?;
            }
        }
        Some(out)
    }

    /// `image` at the new size: painted again from `strokes` where they
    /// make what it shows, else as a picture.
    fn image(&self, image: &Image, strokes: &[Arc<StrokeRecord>]) -> Option<Image> {
        if image.size() == self.size {
            return Some(image.clone());
        }
        if mesh::watch::stopped() {
            return None;
        }
        let cover = self.cover.as_ref().filter(|c| c.size() == image.size());
        let again = self.painted_again(image, strokes);
        let mut out = Image::new(self.size)?;
        let ratio = image.size() as f32 / self.size as f32;
        for index in 0..out.tile_count() {
            let (x0, y0, w, h) = out.tile_area(index);
            let old = |v: u32| v as f32 * ratio;
            // The old texels a part of the new image stands for.
            let area = |x: u32, y: u32, w: u32, h: u32| {
                let first = [old(x), old(y)].map(|v| v.floor() as u32);
                let end = [old(x + w), old(y + h)].map(|v| v.ceil() as u32);
                [first[0], first[1], end[0], end[1]]
            };
            let wrong = |area: [u32; 4]| again.as_ref().is_none_or(|(_, w)| w.any(area));
            let whole = area(x0, y0, w, h);
            if !wrong(whole) {
                let crisp = again.as_ref().and_then(|(crisp, _)| crisp.tile(index));
                out.set_tile(index, crisp.cloned());
                continue;
            }
            // (Reading smoothly reaches a texel further.)
            let bare = is_empty_around(image, whole);
            let mut tile = vec![0; TILE_BYTES];
            for y in 0..h {
                for x in 0..w {
                    let (px, py) = (x0 + x, y0 + y);
                    let pixel = match &again {
                        Some((crisp, wrong)) if !wrong.any(area(px, py, 1, 1)) => {
                            crisp.pixel(px, py)
                        }
                        _ if bare => continue,
                        _ => resampled(image, cover, ratio, (px, py)),
                    };
                    let at = ((y * TILE + x) * 4) as usize;
                    tile[at..at + 4].copy_from_slice(&pixel);
                }
            }
            let painted = tile.iter().skip(3).step_by(4).any(|a| *a != 0);
            out.set_tile(index, painted.then(|| Arc::new(tile)));
        }
        Some(out)
    }

    /// `strokes` painted again at the new size, and where painting them
    /// again at the image's own size doesn't give the image.
    fn painted_again(
        &self,
        image: &Image,
        strokes: &[Arc<StrokeRecord>],
    ) -> Option<(Image, Wrong)> {
        // Dabs are in one object's own space: with several objects sharing
        // the material, which one is unknown.
        let [shape] = self.shapes else {
            return None;
        };
        if strokes.is_empty() || image.is_empty() {
            return None;
        }
        let wrong = Wrong::of(&repaint(strokes, image.size(), shape)?, image)?;
        Some((repaint(strokes, self.size, shape)?, wrong))
    }
}

/// Whether nothing is painted in or beside the texels from column
/// `area[0]` and row `area[1]` up to `area[2]` and `area[3]`.
fn is_empty_around(image: &Image, [x0, y0, x1, y1]: [u32; 4]) -> bool {
    let across = image.tiles_across();
    let tiles = |from: u32, to: u32| from.saturating_sub(1) / TILE..=(to / TILE).min(across - 1);
    tiles(y0, y1).all(|y| tiles(x0, x1).all(|x| image.tile((y * across + x) as usize).is_none()))
}

/// How far apart a texel painted again may be from what is there: what
/// rounding twice gives.
const SAME: i32 = 4;

/// How far round a texel that came out wrong the strokes aren't trusted
/// either: what is painted between the texels there isn't known.
const ROUND_IT: u32 = 2;

/// The texels where strokes painted again aren't what is there, and those
/// close to them: a bit each, row by row.
struct Wrong {
    size: u32,
    across: usize,
    words: Vec<u64>,
}

impl Wrong {
    /// Where `again` isn't `there`; `None` when that is all of the paint.
    fn of(again: &Image, there: &Image) -> Option<Self> {
        let size = there.size();
        let across = there.tiles_across() as usize;
        let mut words = vec![0u64; across * size as usize];
        let mut right = false;
        let empty = [0u8; TILE_BYTES];
        for (index, (a, b)) in again.tiles().iter().zip(there.tiles()).enumerate() {
            if a.is_none() && b.is_none() {
                continue;
            }
            let (column, row) = (index % across, index / across * TILE as usize);
            let a = a.as_deref().map_or(&empty[..], |v| &v[..]);
            let b = b.as_deref().map_or(&empty[..], |v| &v[..]);
            let rows = a.chunks_exact(TILE as usize * 4);
            for (y, (a, b)) in rows.zip(b.chunks_exact(TILE as usize * 4)).enumerate() {
                let Some(word) = words.get_mut((row + y) * across + column) else {
                    break;
                };
                for (x, (p, q)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
                    if differ(p, q) {
                        *word |= 1 << x;
                    } else {
                        right |= q[3] > 0;
                    }
                }
            }
        }
        right.then(|| {
            let mut wrong = Self {
                size,
                across,
                words,
            };
            (0..ROUND_IT).for_each(|_| wrong.grow());
            wrong
        })
    }

    /// Takes in the texels beside those already wrong.
    fn grow(&mut self) {
        let across = self.across;
        let mut wide = self.words.clone();
        for (row, out) in self
            .words
            .chunks_exact(across)
            .zip(wide.chunks_exact_mut(across))
        {
            for x in 0..across {
                let left = if x > 0 { row[x - 1] >> 63 } else { 0 };
                let right = row.get(x + 1).map_or(0, |r| r << 63);
                out[x] = row[x] | row[x] << 1 | row[x] >> 1 | left | right;
            }
        }
        for y in 0..self.size as usize {
            for x in 0..across {
                let above = y.checked_sub(1).map_or(0, |y| wide[y * across + x]);
                let below = wide.get((y + 1) * across + x).copied().unwrap_or(0);
                self.words[y * across + x] = wide[y * across + x] | above | below;
            }
        }
    }

    /// Whether any texel from `x0`, `y0` up to `x1`, `y1` is wrong.
    fn any(&self, [x0, y0, x1, y1]: [u32; 4]) -> bool {
        let (x1, y1) = (x1.min(self.size), y1.min(self.size));
        if x0 >= x1 {
            return false;
        }
        (y0..y1).any(|y| {
            (x0 / TILE..=(x1 - 1) / TILE).any(|tile| {
                let left = tile * TILE;
                let from = x0.max(left) - left;
                let to = (x1 - 1 - left).min(TILE - 1);
                let bits = (u64::MAX << from) & (u64::MAX >> (TILE - 1 - to));
                self.words[y as usize * self.across + tile as usize] & bits != 0
            })
        })
    }
}

/// Whether two texels show something else: by their paint, and by the
/// colours as far as there is paint.
fn differ(p: &[u8], q: &[u8]) -> bool {
    let (a, b) = (i32::from(p[3]), i32::from(q[3]));
    if p == q || (a == 0 && b == 0) {
        return false;
    }
    let laid = |c: u8, a: i32| i32::from(c) * a / 255;
    (a - b).abs() > SAME || (0..3).any(|c| (laid(p[c], a) - laid(q[c], b)).abs() > SAME)
}

/// `strokes` painted on an empty image `size` pixels across, on `shape`;
/// `None` if one of them can't be painted again (projection, clone,
/// smudge, blur, blend and hue shift depend on more than is kept), or when
/// told to stop.
pub fn repaint(strokes: &[Arc<StrokeRecord>], size: u32, shape: &Shape<'_>) -> Option<Image> {
    let mut image = Image::new(size)?;
    // What a fill of the whole material covered doesn't show any more.
    let first = strokes.iter().rposition(|s| covers_all(s, shape));
    let mut picture: Option<Arc<TipPicture>> = None;
    let mut seen = None;
    for stroke in &strokes[first.unwrap_or(0)..] {
        // (Nobody waits for the rest: Stop, or another change since.)
        if mesh::watch::stopped() {
            return None;
        }
        if !matches!(stroke.kind, BrushKind::Paint | BrushKind::Erase) {
            return None;
        }
        let mut canvas = StrokeCanvas::new(image);
        canvas.set_laying(stroke.laying, stroke.seed);
        canvas.lock(stroke.locked);
        // The last stroke's picture again, if this one has the same.
        if let Some(alpha) = &stroke.picture
            && (picture.as_ref()).is_none_or(|p| p.alpha() != alpha)
        {
            picture = Some(Arc::new(TipPicture::new(Arc::clone(alpha))));
        }
        let tip = picture.clone().filter(|_| stroke.picture.is_some());
        let brush = stroke.brush().with_foot(tip.as_deref());
        canvas.set_tip(tip);
        // On a texture that tiles, all of it is what the stroke lay on.
        let around = stroke
            .repeats
            .then(|| crate::flat::whole_square(crate::flat::AROUND));
        let shape = &match &around {
            Some(surface) => Shape {
                id: shape.id,
                surface,
                slots: &[0],
            },
            None => *shape,
        };
        for fill in stroke.fills.iter().filter(|_| stroke.repeats).take(1) {
            let full = Brush {
                hardness: 1.0,
                flow: 1.0,
                ..brush
            };
            let square = crate::flat::whole_square(0);
            let all = crate::fill::fill_area(&square, 0, fill.by, &[0]);
            crate::fill::fill_triangles(&mut canvas, &square, &all, &full);
        }
        for fill in stroke.fills.iter().filter(|_| !stroke.repeats) {
            let at = shape
                .surface
                .triangles()
                .iter()
                .position(|t| t.face == fill.face && shape.slots.contains(&t.slot))?;
            let area = crate::fill::fill_area(shape.surface, at, fill.by, shape.slots);
            let full = Brush {
                hardness: 1.0,
                flow: 1.0,
                ..brush
            };
            crate::fill::fill_triangles(&mut canvas, shape.surface, &area, &full);
        }
        for record in &stroke.figures {
            repaint_figure(&mut canvas, shape, &brush, record, &mut seen);
        }
        repaint_dabs(&mut canvas, shape, brush, stroke);
        image = canvas.image().clone();
        mesh::watch::step(1);
    }
    Some(image)
}

/// Whether `stroke` filled the whole material of `shape` with an opaque
/// colour: everything painted before is under it.
fn covers_all(stroke: &StrokeRecord, shape: &Shape<'_>) -> bool {
    let whole = |fill: &FillRecord| {
        fill.by == FillBy::Material
            && (shape.surface.triangles().iter())
                .any(|t| t.face == fill.face && shape.slots.contains(&t.slot))
    };
    let covers = stroke.kind == BrushKind::Paint && stroke.color[3] == 255 && !stroke.locked;
    covers && (stroke.fills.iter().any(whole) || stroke.repeats && !stroke.fills.is_empty())
}

/// What a view sees of the shape, kept from one figure to the next.
type Seen = Option<(View, Vec2, DepthMap)>;

/// A clean shape laid again: as clean at this size as it was at its own.
/// What the shape itself hid from its view stays bare; what other objects
/// hid isn't known.
fn repaint_figure(
    canvas: &mut StrokeCanvas,
    shape: &Shape<'_>,
    brush: &Brush,
    record: &FigureRecord,
    seen: &mut Seen,
) {
    let bounds = record.figure.bounds();
    let ready = (&record.figure.ready(), bounds);
    let Some(view) = &record.view else {
        let on = FigureOn::Texture(shape.surface, shape.slots);
        return paint_figure(canvas, &on, ready, brush, brush.color);
    };
    let room = DepthMap::room_for(view, bounds);
    if !brush.through && !matches!(seen, Some((v, r, _)) if v == view && *r == room) {
        let depth = DepthMap::reaching(shape.surface, Mat4::IDENTITY, view, &[], bounds);
        *seen = Some((*view, room, depth));
    }
    let on = FigureOn::Model(Target {
        surface: shape.surface,
        slots: shape.slots,
        model: Mat4::IDENTITY,
        view,
        depth: seen.as_ref().map(|s| &s.2).filter(|_| !brush.through),
    });
    paint_figure(canvas, &on, ready, brush, brush.color);
}

/// A stroke's kept dabs painted again: those on the shape together, shared
/// out over the processor's cores.
fn repaint_dabs(canvas: &mut StrokeCanvas, shape: &Shape<'_>, brush: Brush, stroke: &StrokeRecord) {
    let size = canvas.image().size() as f32;
    let mut on_shape = Vec::new();
    for ((seed, gone), dab) in stroke.seeds().zip(stroke.gone()).zip(&stroke.dabs) {
        let Some(uv) = dab.flat_uv() else {
            // Seen straight on from the way the camera was, one point a
            // unit.
            let reach = (dab.radius * 4.0).max(1.0);
            let view = flat_view(dab.at, dab.toward, reach, dab.mirrored);
            if let Some((screen, _)) = view.screen(dab.at) {
                on_shape.push((view, screen, dab, (seed, gone)));
            }
            continue;
        };
        let centre = Vec2::new(uv.x * size, (1.0 - uv.y) * size);
        let radius = dab.radius * size;
        let brush = Brush { radius, ..brush };
        let dab = crate::flat::FlatDab {
            centre,
            radius,
            strength: dab.strength,
            angle: dab.way.truncate().to_angle(),
            seed,
            lean: dab.lean,
            mirrored: dab.mirrored,
            gone,
            sprout: dab.sprout,
        };
        if stroke.repeats {
            crate::flat::paint_wrapped_dab(canvas, &brush, &dab);
        } else {
            crate::flat::paint_flat_dab(canvas, shape.surface, shape.slots, &brush, &dab);
        }
    }
    let jobs: Vec<DabJob<'_>> = on_shape
        .iter()
        .map(|(view, screen, dab, (seed, gone))| DabJob {
            target: Target {
                surface: shape.surface,
                slots: shape.slots,
                model: Mat4::IDENTITY,
                view,
                depth: None,
            },
            brush: Brush {
                radius: dab.radius,
                ..brush
            },
            dab: Dab {
                screen: *screen,
                world: dab.at,
                radius: dab.radius,
                world_radius: dab.radius,
                strength: dab.strength,
                angle: 0.0,
                way: dab.way,
                seed: *seed,
                lean: dab.lean,
                mirrored: dab.mirrored,
                gone: *gone,
                sprout: dab.sprout,
            },
            laying: stroke.laying,
        })
        .collect();
    crate::stroke::paint_dabs(canvas, &jobs);
}

/// An orthographic view looking at `at` from along `toward`, one screen
/// point a unit, `reach` units each way; seen the mirrored way round for
/// mirror painting's other side.
pub(crate) fn flat_view(at: Vec3, toward: Vec3, reach: f32, mirrored: bool) -> View {
    let toward = toward.normalize_or_zero();
    let up = if toward.z.abs() < 0.9 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let eye = at + toward * reach;
    // Across and up on screen, and depth from the eye, each a row.
    let right = up.cross(toward).normalize_or_zero();
    let upward = toward.cross(right);
    let right = if mirrored { -right } else { right };
    let row = |axis: Vec3, scale: f32, from: f32| (axis * scale).extend(from * scale);
    let view_projection = Mat4::from_cols(
        row(right, 1.0 / reach, -at.dot(right)),
        row(upward, 1.0 / reach, -at.dot(upward)),
        row(-toward, 0.5 / reach, eye.dot(toward)),
        glam::Vec4::W,
    )
    .transpose();
    View {
        view_projection,
        size: Vec2::splat(reach * 2.0),
        eye,
        forward: -toward,
        flat: true,
    }
}

/// Texel `at` of `image` resized as a picture, its texels `ratio` times
/// as many across as the new ones': the average of the old ones it covers
/// when that is more than one, read smoothly when less; only those the UV
/// pieces `cover`, so that their edges stay whole.
fn resampled(image: &Image, cover: Option<&Coverage>, ratio: f32, at: (u32, u32)) -> [u8; 4] {
    let across = (ratio.ceil() as u32).clamp(1, 16);
    let place = |k: u32| {
        let step = |v: u32, k: u32| (v as f32 + (k as f32 + 0.5) / across as f32) * ratio - 0.5;
        let at = Vec2::new(step(at.0, k % across), step(at.1, k / across));
        Place::inside(at, image.size())
    };
    let places = (0..across * across).map(place);
    let counts =
        |p: &Place| cover.is_none_or(|c| c.at(p.at.x.round() as i64, p.at.y.round() as i64));
    let mut counted = places.clone().filter(counts).peekable();
    if counted.peek().is_some() {
        average(counted.map(|p| sample(image, &p, cover)))
    } else {
        average(places.map(|p| sample(image, &p, cover)))
    }
}

#[cfg(test)]
mod old_strokes_tests;
#[cfg(test)]
mod tests;
