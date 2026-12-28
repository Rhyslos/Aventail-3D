//! Laying a clean shape as paint
//! ([decision 0350](../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! each texel looks up its place on the shape's flat, the view it was drawn
//! in or the texture itself, and how far apart its neighbours lie there, so
//! that the shape's edge is a texel wide on any texture and any slope.

use super::along::{Fade, fade_of, share_seen};
use super::ready::shared_out;
use super::{Band, EDGE_REACH, StrokeCanvas, Target, clamp_weights, edge_lines, row_span, within};
use crate::brush::Brush;
use crate::figure::ReadyFigure;
use crate::surface::{PaintSurface, tile_shifts};
use glam::{Mat3, Vec2, Vec3};

/// What a figure is laid on.
#[derive(Debug, Clone, Copy)]
pub enum FigureOn<'a> {
    /// The model, through its view: the figure lies on that, in screen
    /// points.
    Model(Target<'a>),
    /// The texture itself, on the pieces of a shape with these material
    /// slots: the figure lies on that, in texture widths, down from the
    /// top.
    Texture(&'a PaintSurface, &'a [u32]),
}

/// A triangle the figure may reach.
struct Piece {
    edges: [(Vec2, Vec2); 3],
    columns: (u32, u32),
    rows: (u32, u32),
    /// From a texel (across, down, 1) to its place on the figure's flat,
    /// times the last of the three.
    to_flat: Mat3,
    /// How it lies on the model.
    lies: Option<Lies>,
}

struct Lies {
    world: [Vec3; 3],
    /// A texel's weights of the second and third corner, as sums of its
    /// place.
    weights: [Vec3; 2],
    normal: Vec3,
    fade: Fade,
    texel_size: f32,
}

/// Lays `figure` on `canvas`, in `color`: a colour, or a channel's value.
/// Of `brush` its kind, its flow and whether it paints through count.
pub fn paint_figure(
    canvas: &mut StrokeCanvas,
    on: &FigureOn<'_>,
    (figure, bounds): (&ReadyFigure, (Vec2, Vec2)),
    brush: &Brush,
    color: [u8; 4],
) {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    paint_on(canvas, on, (figure, bounds), (brush, color), cores);
}

/// [`paint_figure`] on at most `cores` threads.
pub(super) fn paint_on(
    canvas: &mut StrokeCanvas,
    on: &FigureOn<'_>,
    (figure, bounds): (&ReadyFigure, (Vec2, Vec2)),
    (brush, color): (&Brush, [u8; 4]),
    cores: usize,
) {
    let size = canvas.image().size() as f32;
    let through = brush.paints_through();
    let pieces = match on {
        FigureOn::Model(target) => on_model(target, bounds, size, through),
        FigureOn::Texture(surface, slots) => on_texture(surface, slots, bounds, size),
    };
    let Some(first) = pieces.iter().map(|p| p.rows.0).min() else {
        return;
    };
    let last = pieces.iter().map(|p| p.rows.1).max().unwrap_or(first);
    let texels = (pieces.iter())
        .map(|p| u64::from(p.columns.1 - p.columns.0 + 1) * u64::from(p.rows.1 - p.rows.0 + 1))
        .sum();
    // (Its corners are clean and its colour even: no tip, no variation.)
    let brush = Brush {
        tip: crate::Tip::Round,
        form: crate::Form::default(),
        ..*brush
    };
    let color = color.map(f32::from);
    shared_out(canvas, (first, last), (texels, cores), &|band| {
        for piece in &pieces {
            lay(band, piece, (on, figure), (&brush, color));
        }
    });
}

/// The box of texels of a triangle the figure within `bounds` can reach:
/// where its corners lie on the texture, on the triangle's flat.
fn reached(to_flat: &Mat3, (lo, hi): (Vec2, Vec2), texel: &[Vec2; 3]) -> Option<(Vec2, Vec2)> {
    let least = texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH);
    let most = texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH);
    let whole = Some((least, most));
    let back = to_flat.inverse();
    if !back.is_finite() {
        return whole;
    }
    let corners = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)];
    let mut from = Vec2::splat(f32::INFINITY);
    let mut to = Vec2::splat(f32::NEG_INFINITY);
    let mut signs = 0.0;
    for corner in corners {
        let at = back * corner.extend(1.0);
        // One seen past where the flat meets the horizon: no telling.
        if at.z.abs() < 1e-9 {
            return whole;
        }
        signs += at.z.signum();
        from = from.min(at.truncate() / at.z);
        to = to.max(at.truncate() / at.z);
    }
    if signs.abs() < 3.5 || !from.is_finite() || !to.is_finite() {
        return whole;
    }
    let (from, to) = (least.max(from - 1.5), most.min(to + 1.5));
    from.cmple(to).all().then_some((from, to))
}

/// The part of a box on a texture `size` texels across, as columns and
/// rows.
fn texels((lo, hi): (Vec2, Vec2), size: f32) -> Option<[(u32, u32); 2]> {
    let (lo, hi) = (lo.max(Vec2::ZERO), hi.min(Vec2::splat(size - 1.0)));
    if !(lo.is_finite() && hi.is_finite() && lo.cmple(hi).all()) {
        return None;
    }
    let last = size as u32 - 1;
    let of = |a: f32, b: f32| (a.floor() as u32, (b.ceil() as u32).min(last));
    Some([of(lo.x, hi.x), of(lo.y, hi.y)])
}

fn on_texture(
    surface: &PaintSurface,
    slots: &[u32],
    bounds: (Vec2, Vec2),
    size: f32,
) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let margin = Vec2::splat(2.0);
    let (lo, hi) = (bounds.0 * size - margin, bounds.1 * size + margin);
    for t in surface
        .triangles()
        .iter()
        .filter(|t| slots.contains(&t.slot))
    {
        let whole = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
        let least = whole[0].min(whole[1]).min(whole[2]);
        let most = whole[0].max(whole[1]).max(whole[2]);
        if !(least.cmple(hi).all() && most.cmpge(lo).all()) {
            continue;
        }
        for shift in tile_shifts(&whole, size) {
            let texel = whole.map(|p| p + shift);
            if (texel[1] - texel[0]).perp_dot(texel[2] - texel[0]).abs() < 1e-9 {
                continue;
            }
            // The figure lies where the piece does, and comes back onto the
            // texture with it.
            let to_flat =
                Mat3::from_scale(Vec2::splat(1.0 / size)) * Mat3::from_translation(-shift);
            let area = reached(&to_flat, bounds, &texel).and_then(|area| texels(area, size));
            let Some([columns, rows]) = area else {
                continue;
            };
            pieces.push(Piece {
                edges: edge_lines(&texel),
                columns,
                rows,
                to_flat,
                lies: None,
            });
        }
    }
    pieces
}

fn on_model(target: &Target<'_>, bounds: (Vec2, Vec2), size: f32, through: bool) -> Vec<Piece> {
    let view = target.view;
    let mirrored = target.model.determinant() < 0.0;
    let room = Vec2::splat(1.0);
    let (lo, hi) = (bounds.0 - room, bounds.1 + room);
    let mut pieces = Vec::new();
    for (i, t) in target.surface.triangles().iter().enumerate() {
        if !target.slots.contains(&t.slot) {
            continue;
        }
        let world = t.points.map(|p| target.model.transform_point3(p));
        let clip = world.map(|p| view.view_projection * p.extend(1.0));
        // Behind the camera, or beside the figure altogether.
        if clip.iter().all(|c| c.w <= 1e-6) {
            continue;
        }
        if clip.iter().all(|c| c.w > 1e-6) {
            let seen = clip.map(|c| Vec2::new(c.x / c.w + 1.0, 1.0 - c.y / c.w) * 0.5 * view.size);
            let least = seen[0].min(seen[1]).min(seen[2]);
            let most = seen[0].max(seen[1]).max(seen[2]);
            if !(least.cmple(hi).all() && most.cmpge(lo).all()) {
                continue;
            }
        }
        let mut normal = (world[1] - world[0])
            .cross(world[2] - world[0])
            .normalize_or_zero();
        if mirrored {
            normal = -normal;
        }
        let away = |p: &Vec3| normal.dot(view.toward_camera(*p)) <= 0.0;
        if !through && world.iter().all(away) {
            continue;
        }
        let fade = match through {
            true => Fade::None,
            false => fade_of(target, i, &world, normal),
        };
        let whole = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
        for shift in tile_shifts(&whole, size) {
            let texel = whole.map(|p| p + shift);
            let [a, b, c] = texel;
            let (v0, v1) = (b - a, c - a);
            let den = v0.perp_dot(v1);
            if den.abs() < 1e-14 {
                continue;
            }
            let weights = [
                Vec3::new(v1.y, -v1.x, v1.x * a.y - a.x * v1.y) / den,
                Vec3::new(-v0.y, v0.x, a.x * v0.y - v0.x * a.y) / den,
            ];
            // Each corner on the view, not divided yet: a texel's is the
            // same sum of them as its place on the shape.
            let half = view.size * 0.5;
            let at = clip.map(|c| Vec3::new((c.x + c.w) * half.x, (c.w - c.y) * half.y, c.w));
            let (by_v, by_w) = (at[1] - at[0], at[2] - at[0]);
            let by = |k: usize| by_v * weights[0][k] + by_w * weights[1][k];
            let to_flat = Mat3::from_cols(by(0), by(1), by(2) + at[0]);
            let area = reached(&to_flat, bounds, &texel).and_then(|area| texels(area, size));
            let Some([columns, rows]) = area else {
                continue;
            };
            pieces.push(Piece {
                edges: edge_lines(&texel),
                columns,
                rows,
                to_flat,
                lies: Some(Lies {
                    world,
                    weights,
                    normal,
                    fade,
                    texel_size: super::texel_size(&world, &texel),
                }),
            });
        }
    }
    pieces
}

impl Lies {
    /// Where a texel at `at` (across, down, 1) lies in the world, and its
    /// weights of the corners: just outside the triangle, on its flat
    /// carried on, but not far off where it is drawn out.
    fn place(&self, at: Vec3) -> (Vec3, [f32; 3]) {
        let (v, w) = (self.weights[0].dot(at), self.weights[1].dot(at));
        let mut weights = [1.0 - v - w, v, w];
        if weights.iter().any(|k| *k < 0.0) {
            let held = clamp_weights(weights);
            let off = sum(&self.world, weights).distance(sum(&self.world, held));
            if off.is_nan() || off > self.texel_size * 1.5 {
                weights = held;
            }
        }
        (sum(&self.world, weights), weights)
    }

    /// How much of the paint a texel there takes, seen at `screen`: none
    /// where it can't be seen.
    fn takes(
        &self,
        target: &Target<'_>,
        (at, weights): (Vec3, [f32; 3]),
        screen: Vec2,
        through: bool,
    ) -> f32 {
        if through {
            return 1.0;
        }
        let share = match &self.fade {
            Fade::AtTheOutline(normals) => {
                let toward = target.view.toward_camera(at);
                if self.normal.dot(toward) <= 0.0 {
                    return 0.0;
                }
                share_seen(sum(normals, weights).normalize_or_zero().dot(toward))
            }
            _ => 1.0,
        };
        let hidden = |d: &super::DepthMap| !d.visible(screen, target.view.distance(at));
        if share > 0.0 && target.depth.is_some_and(hidden) {
            return 0.0;
        }
        share
    }
}

/// The corners' `values` as `weights` mix them.
fn sum(values: &[Vec3; 3], weights: [f32; 3]) -> Vec3 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

/// Lays the part of the figure on `piece` within `band`.
fn lay(
    band: &mut Band<'_>,
    piece: &Piece,
    (on, figure): (&FigureOn<'_>, &ReadyFigure),
    (brush, color): (&Brush, [f32; 4]),
) {
    let first = piece.rows.0.max(band.rows.start);
    let last = piece.rows.1.min(band.rows.end.saturating_sub(1));
    let through = brush.paints_through();
    // How a step across and one down change its place, before dividing.
    let (across, down) = (piece.to_flat.x_axis, piece.to_flat.y_axis);
    for y in first..=last {
        let py = y as f32 + 0.5;
        let Some((from, to)) = row_span(&piece.edges, py, piece.columns) else {
            continue;
        };
        for x in from..=to {
            let p = Vec2::new(x as f32 + 0.5, py);
            if !within(&piece.edges, p) {
                continue;
            }
            let at = p.extend(1.0);
            let flat = piece.to_flat * at;
            if flat.z <= 1e-6 {
                continue;
            }
            let place = flat.truncate() / flat.z;
            let span = |by: Vec3| (by.truncate() - place * by.z) / flat.z;
            let mut cover = figure.cover(place, [span(across), span(down)]);
            if cover <= 0.0 {
                continue;
            }
            if let (Some(lies), FigureOn::Model(target)) = (&piece.lies, on) {
                cover *= lies.takes(target, lies.place(at), place, through);
            }
            if cover > 0.0 {
                // (Its flat on the model is the view.)
                let wide = (span(across).length() + span(down).length()) * 0.5;
                let screen = piece.lies.as_ref().map(|_| (place, wide));
                band.cover_at(x, y, cover, (brush, color), screen);
            }
        }
    }
}

#[cfg(test)]
mod tests;
