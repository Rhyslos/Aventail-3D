//! Painting flat in the UV Editor ([decision 0180](../../../docs/decisions/0180-painting-in-the-uv-editor.md)):
//! a dab is a circle on the texture itself, painting only the texels of
//! the shape's UV pieces that belong to the texture set (and those just
//! outside their edges, as on the model), so paint never lands in the
//! empty space between pieces.

use crate::brush::Brush;
use crate::form::{Stamp, tinted};
use crate::stroke::effects::{self, EffectDab, Texels, Under};
use crate::stroke::{StrokeCanvas, has_tints, texel_size};
use crate::surface::{PaintSurface, barycentric, tile_shifts};
use crate::tip::{TipDab, TipTexel};
use glam::{UVec2, Vec2, Vec3};
use std::ops::Range;

/// How far outside a piece's edge (in texels) a texel is still painted.
const EDGE_REACH: f32 = 0.75;

/// A dab flat on the texture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatDab {
    /// Its middle, in texels (row 0 at the top).
    pub centre: Vec2,
    /// Its radius in texels.
    pub radius: f32,
    /// How strongly it covers, 0 to 1: the pen's pressure on the flow.
    pub strength: f32,
    /// Which way the stroke goes, in radians, in texels: x right, y down
    /// (decision 0185).
    pub angle: f32,
    /// Its number in the stroke, for tips that scatter.
    pub seed: u32,
    /// How the pen leans, along the stroke and across it.
    pub lean: Vec2,
    /// Whether it is mirror painting's other side.
    pub mirrored: bool,
    /// How far the stroke had gone, in the brush's radii
    /// ([`crate::tip::gone_on`]).
    pub gone: f32,
    /// How it grows from the stroke, for a brush whose dabs do
    /// ([`Brush::growing`]).
    pub sprout: crate::Sprout,
}

impl FlatDab {
    /// A dab at `centre`, `radius` texels in radius, at full strength.
    pub fn at(centre: Vec2, radius: f32) -> Self {
        Self {
            centre,
            radius,
            strength: 1.0,
            angle: 0.0,
            seed: 0,
            lean: Vec2::ZERO,
            mirrored: false,
            gone: 0.0,
            sprout: crate::Sprout::None,
        }
    }

    /// How its tip lies.
    fn tip(&self, brush: &Brush) -> TipDab {
        TipDab {
            radius: self.radius,
            turn: self.angle.sin_cos(),
            seed: self.seed,
            stroke: brush.seed,
            lean: self.lean,
            gone: self.gone,
            flipped: self.mirrored,
        }
    }

    /// The dab as it differs from the others of its stroke (decision 0349),
    /// how much further its tip is turned, and the colour it lays.
    fn varied(&self, brush: &Brush) -> (Self, f32, [f32; 4]) {
        let by = brush.varied(self.seed, self.sprout);
        let across = Vec2::from_angle(self.angle);
        let down = across.perp() * if self.mirrored { -1.0 } else { 1.0 };
        let color = if has_tints(brush) {
            tinted(brush.color, by.colour)
        } else {
            brush.color.map(f32::from)
        };
        let dab = Self {
            centre: self.centre + (across * by.place.x + down * by.place.y) * self.radius,
            radius: self.radius * by.size,
            strength: self.strength * by.strength,
            ..*self
        };
        (dab, by.turn, color)
    }

    fn is_real(&self) -> bool {
        self.radius > 0.0 && self.radius.is_finite() && self.centre.is_finite()
    }

    /// How far it is looked for texels round it: a brush that softens looks
    /// further than it paints.
    fn reach(&self, brush: &Brush) -> f32 {
        self.radius * effects::looks_to(brush, self.radius) + 1.0
    }
}

/// A texel under a flat dab.
struct Texel {
    x: u32,
    y: u32,
    /// Where it lies from the dab's middle, in texels.
    offset: Vec2,
    /// Where it lies on the shape, for the grain.
    on_shape: Vec3,
}

/// The parts of a shape's pieces under a flat dab: each triangle's corners
/// in texels and on the shape, and the dab's middle there.
struct OnPieces<'a> {
    parts: Vec<([Vec2; 3], [Vec3; 3], Vec2)>,
    dab: &'a FlatDab,
    reach: f32,
    size: u32,
}

impl<'a> OnPieces<'a> {
    fn of(surface: &PaintSurface, slots: &[u32], dab: &'a FlatDab, reach: f32, size: u32) -> Self {
        let side = size as f32;
        let mut parts = Vec::new();
        let far = Vec2::splat(reach);
        let middle = Vec2::new(dab.centre.x / side, 1.0 - dab.centre.y / side);
        for i in surface.on_texture().near(middle, (reach + 1.0) / side) {
            let t = &surface.triangles()[i];
            if !slots.contains(&t.slot) {
                continue;
            }
            let whole = t.uvs.map(|uv| Vec2::new(uv.x * side, (1.0 - uv.y) * side));
            // (Quick: most triangles are nowhere near.)
            let lo = whole[0].min(whole[1]).min(whole[2]) - Vec2::splat(EDGE_REACH);
            let hi = whole[0].max(whole[1]).max(whole[2]) + Vec2::splat(EDGE_REACH);
            if !(lo.cmple(dab.centre + far).all() && hi.cmpge(dab.centre - far).all()) {
                continue;
            }
            // Past the square the texture repeats: the triangle and the dab
            // on it are moved back onto it together (decision 0202).
            for shift in tile_shifts(&whole, side) {
                parts.push((whole.map(|p| p + shift), t.points, dab.centre + shift));
            }
        }
        Self {
            parts,
            dab,
            reach,
            size,
        }
    }

    /// The box of texels the dab reaches on a part.
    fn area(&self, (texel, _, centre): &([Vec2; 3], [Vec3; 3], Vec2)) -> Option<(UVec2, UVec2)> {
        let far = Vec2::splat(self.reach);
        let lo = (texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH))
            .max(*centre - far)
            .max(Vec2::ZERO);
        let hi = (texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH))
            .min(*centre + far)
            .min(Vec2::splat(self.size as f32 - 1.0));
        let some = lo.cmple(hi).all() && lo.is_finite() && hi.is_finite();
        some.then(|| (lo.floor().as_uvec2(), hi.ceil().as_uvec2()))
    }

    /// Each texel in `rows`, every `stride`th of them both ways.
    fn each_texel(&self, rows: Range<u32>, stride: u32, mut found: impl FnMut(&Texel)) {
        let taken = |v: u32| stride <= 1 || v % stride == stride / 2;
        for part in &self.parts {
            let (texel, points, centre) = part;
            let area = (texel[1] - texel[0]).perp_dot(texel[2] - texel[0]);
            let Some((lo, hi)) = self.area(part).filter(|_| area.abs() >= 1e-9) else {
                continue;
            };
            let sign = area.signum();
            let edges = [(0, 1), (1, 2), (2, 0)].map(|(a, b)| {
                let e = texel[b] - texel[a];
                (texel[a], Vec2::new(-e.y, e.x).normalize_or_zero() * sign)
            });
            for y in lo.y.max(rows.start)..=hi.y.min(rows.end.saturating_sub(1)) {
                if !taken(y) {
                    continue;
                }
                for x in lo.x..=hi.x {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let within =
                        |(on, inside): &(Vec2, Vec2)| (p - *on).dot(*inside) >= -EDGE_REACH;
                    if !taken(x) || !edges.iter().all(within) {
                        continue;
                    }
                    let v = (p - texel[0]).perp_dot(texel[2] - texel[0]) / area;
                    let w = (texel[1] - texel[0]).perp_dot(p - texel[0]) / area;
                    found(&Texel {
                        x,
                        y,
                        offset: p - *centre,
                        on_shape: points[0]
                            + (points[1] - points[0]) * v
                            + (points[2] - points[0]) * w,
                    });
                }
            }
        }
    }
}

impl Texels for OnPieces<'_> {
    fn each(&self, rows: Range<u32>, stride: u32, found: &mut dyn FnMut(Under)) {
        self.each_texel(rows, stride, |t| found(under(t, self.dab.radius)));
    }

    fn extent(&self) -> Option<((u32, u32), u64)> {
        extent(self.parts.iter().filter_map(|p| self.area(p)))
    }
}

fn under(t: &Texel, radius: f32) -> Under {
    Under {
        x: t.x,
        y: t.y,
        place: t.offset / radius,
        share: 1.0,
        screen: None,
    }
}

/// The first and last row of `areas`, and how many texels they hold.
fn extent(areas: impl Iterator<Item = (UVec2, UVec2)>) -> Option<((u32, u32), u64)> {
    let mut found: Option<((u32, u32), u64)> = None;
    for (lo, hi) in areas {
        let many = u64::from(hi.x - lo.x + 1) * u64::from(hi.y - lo.y + 1);
        let ((first, last), count) = found.unwrap_or(((lo.y, hi.y), 0));
        found = Some(((first.min(lo.y), last.max(hi.y)), count + many));
    }
    found
}

/// How much of texel `t`, `of_grain` of the grain's width, a flat dab
/// covers; `stamp` for one laid as decision 0337 has it.
fn weight(
    stamp: Option<&Stamp<'_>>,
    brush: &Brush,
    dab: &FlatDab,
    t: &Texel,
    of_grain: f32,
) -> f32 {
    let share = if let Some(stamp) = stamp {
        let texel = TipTexel {
            offset: t.offset,
            size: 1.0,
            round: 0.0,
            of_grain,
        };
        stamp.lays(&texel, || crate::grain::at(t.on_shape, brush.grain))
    } else {
        let round = brush.falloff(t.offset.length(), dab.radius);
        let place = (t.x, t.y);
        (brush.tip).weight(t.offset, dab.radius, dab.angle, dab.seed, place, round)
    };
    share * dab.strength.clamp(0.0, 1.0)
}

/// Lays a brush that looks at all that lies under its dab.
fn lay_effect(
    canvas: &mut StrokeCanvas,
    brush: &Brush,
    (dab, turn): (&FlatDab, f32),
    by_piece: bool,
    texels: &impl Texels,
) {
    let effect = EffectDab {
        texels: dab.radius,
        strength: dab.strength,
        mirrored: dab.mirrored,
        by_piece,
        tip: TipDab {
            radius: 1.0,
            ..dab.tip(brush)
        },
        turn,
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    effects::lay(canvas, brush, &effect, texels, cores);
}

/// Paints one dab of `brush` on the texture itself, on the parts of
/// `surface`'s pieces whose material slot is one of `slots`.
pub fn paint_flat_dab(
    canvas: &mut StrokeCanvas,
    surface: &PaintSurface,
    slots: &[u32],
    brush: &Brush,
    dab: &FlatDab,
) {
    if !dab.is_real() {
        return;
    }
    let (dab, turn, color) = &dab.varied(brush);
    let turn = *turn;
    let size = canvas.image().size();
    let on = OnPieces::of(surface, slots, dab, dab.reach(brush), size);
    if effects::looks_under(brush.kind) {
        lay_effect(canvas, brush, (dab, turn), true, &on);
        return;
    }
    let fine = canvas.laying().is_fine();
    let picture = canvas.tip_picture();
    let stamp = Stamp::new(brush, dab.tip(brush), turn, picture.as_deref(), 1.0);
    let stamp = fine.then_some(&stamp);
    for part in &on.parts {
        // How much of the grain's width a texel is there.
        let of_grain = if fine && brush.tip.has_grain() {
            texel_size(&part.1, &part.0) / brush.grain.max(1e-9)
        } else {
            0.0
        };
        let one = OnPieces {
            parts: vec![*part],
            ..on
        };
        one.each_texel(0..size, 1, |t| {
            let weight = weight(stamp, brush, dab, t, of_grain);
            if weight > 0.0 {
                canvas.cover_in((t.x, t.y), weight, brush, *color);
            }
        });
    }
}

/// The texels under a flat dab on a texture that repeats: all of it, those
/// past an edge coming back in on the other side.
struct OnRepeating<'a> {
    dab: &'a FlatDab,
    centre: Vec2,
    /// Whether the dab reaches every texel, each then taking its nearest
    /// copy of it (the one that covers it most).
    whole: bool,
    lo: (i64, i64),
    hi: (i64, i64),
    size: i64,
}

impl<'a> OnRepeating<'a> {
    fn of(dab: &'a FlatDab, reach: f32, size: u32) -> Self {
        let n = size as f32;
        // The dab's middle brought onto the texture.
        let centre = Vec2::new(dab.centre.x.rem_euclid(n), dab.centre.y.rem_euclid(n));
        let reach = reach.ceil() as i64;
        let size = i64::from(size);
        let whole = 2 * reach + 1 >= size;
        let (x, y) = (centre.x.floor() as i64, centre.y.floor() as i64);
        let (lo, hi) = if whole {
            ((0, 0), (size - 1, size - 1))
        } else {
            ((x - reach, y - reach), (x + reach, y + reach))
        };
        Self {
            dab,
            centre,
            whole,
            lo,
            hi,
            size,
        }
    }

    fn each_texel(&self, rows: Range<u32>, stride: u32, mut found: impl FnMut(&Texel)) {
        let taken = |v: u32| stride <= 1 || v % stride == stride / 2;
        let n = self.size as f32;
        let nearest = |d: f32| {
            if self.whole {
                d - (d / n).round() * n
            } else {
                d
            }
        };
        for y in self.lo.1..=self.hi.1 {
            let wy = y.rem_euclid(self.size) as u32;
            if !rows.contains(&wy) || !taken(wy) {
                continue;
            }
            for x in self.lo.0..=self.hi.0 {
                let wx = x.rem_euclid(self.size) as u32;
                if !taken(wx) {
                    continue;
                }
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let offset = Vec2::new(nearest(p.x - self.centre.x), nearest(p.y - self.centre.y));
                found(&Texel {
                    x: wx,
                    y: wy,
                    offset,
                    on_shape: crate::grain::on_repeating(p.x / n, p.y / n),
                });
            }
        }
    }
}

impl Texels for OnRepeating<'_> {
    fn each(&self, rows: Range<u32>, stride: u32, found: &mut dyn FnMut(Under)) {
        self.each_texel(rows, stride, |t| found(under(t, self.dab.radius)));
    }

    fn extent(&self) -> Option<((u32, u32), u64)> {
        let many = (self.hi.0 - self.lo.0 + 1) * (self.hi.1 - self.lo.1 + 1);
        // Past an edge its rows go on at the other side: all of them.
        Some(((0, self.size as u32 - 1), many.unsigned_abs()))
    }
}

/// Paints one dab of `brush` on a texture that repeats (a Painted box in
/// a material graph, decision 0282): the whole texture is paintable, and
/// a dab reaching past an edge comes back in on the other side, so the
/// paint stays seamless. The dab's middle may be anywhere: it wraps.
pub fn paint_wrapped_dab(canvas: &mut StrokeCanvas, brush: &Brush, dab: &FlatDab) {
    if !dab.is_real() {
        return;
    }
    let (dab, turn, color) = &dab.varied(brush);
    let turn = *turn;
    let size = canvas.image().size();
    let on = OnRepeating::of(dab, dab.reach(brush), size);
    if effects::looks_under(brush.kind) {
        lay_effect(canvas, brush, (dab, turn), false, &on);
        return;
    }
    let of_grain = 1.0 / size as f32 / brush.grain.max(1e-9);
    let picture = canvas.tip_picture();
    let stamp = Stamp::new(brush, dab.tip(brush), turn, picture.as_deref(), 1.0);
    on.each_texel(0..size, 1, |t| {
        let weight = weight(Some(&stamp), brush, dab, t, of_grain);
        if weight > 0.0 {
            canvas.cover_in((t.x, t.y), weight, brush, *color);
        }
    });
}

/// How many times over a clean shape may lie past the square, each way, and
/// still come back onto a texture that tiles.
pub const AROUND: u8 = 2;

/// A flat shape that takes up the whole square of the texture, and `around`
/// more squares on every side of it: what is painted on a texture that
/// tiles ([`crate::TextureSet::repeats`]), where a shape's pieces don't
/// count. One polygon, in material slot 0.
pub fn whole_square(around: u8) -> PaintSurface {
    let far = f32::from(around);
    let at = |x: f32, y: f32| Vec2::new(x, y);
    let (lo, hi) = (-far, 1.0 + far);
    let corners = [at(lo, lo), at(hi, lo), at(hi, hi), at(lo, hi)];
    let triangle = |ids: [usize; 3]| crate::surface::PaintTriangle {
        points: ids.map(|i| corners[i].extend(0.0)),
        uvs: ids.map(|i| corners[i]),
        normal: Vec3::Z,
        slot: 0,
        face: 0,
        corners: ids.map(|i| i as u32),
    };
    PaintSurface::from_triangles(vec![triangle([0, 1, 2]), triangle([0, 2, 3])])
}

/// How far off a triangle a place on the texture may lie and still count as
/// on it, in texture widths: more than what `barycentric` is given.
const NEAR: f32 = 1e-3;

/// The triangle (by index) whose UVs cover `uv` on `surface`, if any.
pub fn triangle_at(surface: &PaintSurface, uv: Vec2) -> Option<usize> {
    let lies_on = |i: &usize| {
        barycentric(uv, surface.triangles()[*i].uvs).is_some_and(|w| w.iter().all(|v| *v >= -1e-4))
    };
    surface
        .on_texture()
        .near(uv, NEAR)
        .into_iter()
        .find(lies_on)
}

/// The triangle whose paint shows at `uv`: the one there ([`triangle_at`]),
/// or one past the square whose texture repeats there, and how far off it
/// lies, in whole squares.
pub fn triangle_shown_at(surface: &PaintSurface, uv: Vec2) -> Option<(usize, Vec2)> {
    if let Some(i) = triangle_at(surface, uv) {
        return Some((i, Vec2::ZERO));
    }
    let in_the_square = uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all();
    if !in_the_square {
        return None;
    }
    surface
        .on_texture()
        .near(uv, NEAR)
        .into_iter()
        .find_map(|i| {
            let t = &surface.triangles()[i];
            // (Whole squares, so up or down makes no difference.)
            tile_shifts(&t.uvs, 1.0).into_iter().find_map(|shift| {
                let there = uv - shift;
                barycentric(there, t.uvs)
                    .is_some_and(|w| w.iter().all(|v| *v >= -1e-4))
                    .then_some((i, -shift))
            })
        })
}

/// The material slot of the piece under `uv` on `surface`, if any.
pub fn slot_at(surface: &PaintSurface, uv: Vec2) -> Option<u32> {
    triangle_at(surface, uv).map(|i| surface.triangles()[i].slot)
}

#[cfg(test)]
mod tiling_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::Image;
    use mesh::PrimitiveKind;

    #[test]
    fn a_flat_dab_paints_only_inside_the_pieces() {
        let surface = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh());
        let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
        let brush = Brush::default();
        // A dab over the whole texture: only the cube's pieces are painted.
        paint_flat_dab(
            &mut canvas,
            &surface,
            &[0],
            &brush,
            &FlatDab::at(Vec2::splat(128.0), 400.0),
        );
        let image = canvas.image();
        let size = image.size() as f32;
        let mut inside = 0;
        let mut outside = 0;
        for y in 0..image.size() {
            for x in 0..image.size() {
                let uv = Vec2::new((x as f32 + 0.5) / size, 1.0 - (y as f32 + 0.5) / size);
                let painted = image.pixel(x, y)[3] > 0;
                let in_piece = slot_at(&surface, uv).is_some();
                match (painted, in_piece) {
                    (true, true) => inside += 1,
                    (true, false) => outside += 1,
                    _ => {}
                }
            }
        }
        assert!(inside > 1000);
        // Only a thin rim just outside the pieces' edges.
        assert!(outside < inside / 10, "{outside} outside, {inside} inside");
    }

    #[test]
    fn a_small_flat_dab_is_a_disc() {
        let surface = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh());
        // A point well inside the first piece.
        let t = surface.triangles()[0];
        let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
        let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
        let brush = Brush {
            hardness: 1.0,
            ..Brush::default()
        };
        let centre = Vec2::new(uv.x * 512.0, (1.0 - uv.y) * 512.0);
        paint_flat_dab(
            &mut canvas,
            &surface,
            &[0],
            &brush,
            &FlatDab::at(centre, 5.0),
        );
        let image = canvas.image();
        let count = (0..512u32)
            .flat_map(|y| (0..512u32).map(move |x| (x, y)))
            .filter(|&(x, y)| image.pixel(x, y)[3] > 0)
            .count() as f32;
        let disc = std::f32::consts::PI * 25.0;
        assert!((count - disc).abs() < disc * 0.3, "{count}");
    }

    #[test]
    fn other_slots_and_odd_input_paint_nothing() {
        let surface = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh());
        let mut canvas = StrokeCanvas::new(Image::new(64).unwrap());
        let brush = Brush::default();
        paint_flat_dab(
            &mut canvas,
            &surface,
            &[7],
            &brush,
            &FlatDab::at(Vec2::splat(32.0), 50.0),
        );
        paint_flat_dab(
            &mut canvas,
            &surface,
            &[0],
            &brush,
            &FlatDab::at(Vec2::splat(f32::NAN), 5.0),
        );
        paint_flat_dab(
            &mut canvas,
            &surface,
            &[0],
            &brush,
            &FlatDab::at(Vec2::splat(32.0), 0.0),
        );
        assert!(canvas.image().is_empty());
        assert!(slot_at(&surface, Vec2::splat(-5.0)).is_none());
    }

    #[test]
    fn a_weaker_dab_covers_less() {
        let surface = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh());
        let t = surface.triangles()[0];
        let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
        let centre = Vec2::new(uv.x * 256.0, (1.0 - uv.y) * 256.0);
        let brush = Brush {
            hardness: 1.0,
            ..Brush::default()
        };
        let alpha = |strength: f32| {
            let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
            paint_flat_dab(
                &mut canvas,
                &surface,
                &[0],
                &brush,
                &FlatDab {
                    strength,
                    ..FlatDab::at(centre, 4.0)
                },
            );
            canvas.image().pixel(centre.x as u32, centre.y as u32)[3]
        };
        assert!(alpha(0.25) < alpha(1.0));
        assert!(alpha(0.25) > 0);
        assert_eq!(alpha(0.0), 0);
    }

    fn wrapped(size: u32, centre: Vec2, radius: f32) -> Image {
        let mut canvas = StrokeCanvas::new(Image::new(size).unwrap());
        let brush = Brush {
            hardness: 1.0,
            ..Brush::default()
        };
        paint_wrapped_dab(&mut canvas, &brush, &FlatDab::at(centre, radius));
        canvas.image().clone()
    }

    #[test]
    fn a_dab_over_a_corner_comes_back_in_every_corner() {
        let image = wrapped(256, Vec2::new(1.0, 1.0), 6.0);
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255), (3, 3)] {
            assert!(image.pixel(x, y)[3] > 0, "({x}, {y})");
        }
        assert_eq!(image.pixel(128, 128)[3], 0);
        // The same dab anywhere a whole texture away paints the same.
        assert_eq!(image, wrapped(256, Vec2::new(257.0, -255.0), 6.0));
    }

    #[test]
    fn a_dab_painted_across_the_join_matches_one_in_the_middle() {
        // Rolled half a texture, a dab on the join is a dab in the middle.
        let edge = wrapped(256, Vec2::new(0.0, 100.0), 10.0);
        let middle = wrapped(256, Vec2::new(128.0, 100.0), 10.0);
        for y in 0..256 {
            for x in 0..256 {
                assert_eq!(
                    edge.pixel(x, y),
                    middle.pixel((x + 128) % 256, y),
                    "({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn a_dab_wider_than_the_texture_covers_it_all_once() {
        let image = wrapped(64, Vec2::new(10.0, 10.0), 500.0);
        for y in 0..64 {
            for x in 0..64 {
                assert_eq!(image.pixel(x, y)[3], 255);
            }
        }
        // Nothing for a dab of no size, or nowhere.
        assert!(wrapped(64, Vec2::splat(5.0), 0.0).is_empty());
        assert!(wrapped(64, Vec2::splat(f32::NAN), 5.0).is_empty());
    }

    #[test]
    fn pieces_past_the_square_are_painted_where_they_lie_and_where_they_show() {
        // The painter's review (R15): a stroke started there and painted
        // nothing; where its paint shows, there was nothing to start on.
        let mut triangles = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
            .triangles()
            .to_vec();
        let away = Vec2::new(2.0, -1.0);
        for t in &mut triangles {
            t.uvs = t.uvs.map(|uv| uv + away);
        }
        let outside = PaintSurface::from_triangles(triangles);
        let inside = PaintSurface::of(&PrimitiveKind::Cube.standard().mesh());
        let t = inside.triangles()[0];
        let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
        let dab = |surface: &PaintSurface, uv: Vec2| {
            let mut canvas = StrokeCanvas::new(Image::new(256).unwrap());
            let centre = Vec2::new(uv.x * 256.0, (1.0 - uv.y) * 256.0);
            let brush = Brush::default();
            paint_flat_dab(
                &mut canvas,
                surface,
                &[0],
                &brush,
                &FlatDab::at(centre, 40.0),
            );
            canvas.image().clone()
        };
        let there = dab(&inside, uv);
        assert!(there.painted_tiles() > 0);
        assert!(dab(&outside, uv + away) == there, "on the piece");
        assert_eq!(dab(&outside, uv).painted_tiles(), 0);
        // Where it shows: found, with how far off the piece lies.
        assert_eq!(triangle_at(&outside, uv), None);
        assert_eq!(triangle_shown_at(&outside, uv), Some((0, away)));
        assert_eq!(
            triangle_shown_at(&outside, uv + away),
            Some((0, Vec2::ZERO))
        );
        assert_eq!(triangle_shown_at(&outside, uv - away), None);
        assert_eq!(triangle_shown_at(&inside, uv), Some((0, Vec2::ZERO)));
    }
}
