//! Dabs laid along the surface: the Wrap alignment
//! ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)). The
//! surface round the dab is laid out flat ([`crate::wrap`]), and each
//! texel's distance from the middle measured on it.

use super::{Dab, DabJob, EDGE_REACH, Piece, edge_lines};
use crate::surface::tile_shifts;
use crate::wrap::{Laid, Landing, Unfolder, facing_of, land};
use glam::{Mat2, Mat3, Vec2, Vec3};

/// Where a dab wrapped round the surface stops taking on places turned
/// from the camera: none below the first (about 88° from straight on), all
/// from the second (about 85°). Below 90° at all because a shape's outline
/// is made of flat facets: some near it face the camera and some don't,
/// and paint going by which would end in steps.
const FADES: (f32, f32) = (0.035, 0.087);

/// How much of a wrapped dab a place facing the camera by `facing` (1
/// straight on, 0 edge-on) takes.
pub(super) fn share_seen(facing: f32) -> f32 {
    let t = ((facing - FADES.0) / (FADES.1 - FADES.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How a piece laid along the surface lies: its place in the dab's list
/// of ways, and how it is shaded.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lay {
    /// Its first way in the list, and how many follow on from it.
    pub(super) ways: (u32, u32),
    /// Which way its corners face, smooth across soft edges, so the paint
    /// ends evenly along a round shape's outline and not facet by facet;
    /// `None` where every place takes the paint in full.
    pub(super) smooth: Option<[Vec3; 3]>,
}

/// Which way is across and down in a dab on a surface facing `normal`:
/// across along the stroke if the way it goes is known, otherwise along
/// the screen's; down the way the screen's down lies (the other way round
/// on mirror painting's other side).
pub(super) fn axes(job: &DabJob<'_>, normal: Vec3) -> Option<(Vec3, Vec3)> {
    let (dab, view) = (&job.dab, job.target.view);
    let (screen, depth) = view.screen(dab.world)?;
    let flat = |v: Vec3| (v - normal * v.dot(normal)).try_normalize();
    let along = |by: Vec2| flat(view.unproject(screen + by, depth)? - dab.world);
    let (right, below) = (along(Vec2::X), along(Vec2::Y));
    // The screen's own right and down give the hand, even where one of
    // them runs along the normal.
    let hand = match (right, below) {
        (Some(r), Some(b)) => r.cross(b).dot(normal),
        _ => 1.0,
    };
    let across = flat(dab.way)
        .or(right)
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let down = normal.cross(across);
    Some((across, if hand < 0.0 { -down } else { down }))
}

/// The triangles `job`'s dab reaches along the surface, ready to paint on
/// a texture `size` texels across, and every way there. `None` when the
/// dab lies on no surface.
pub(super) fn pieces_along(
    job: &DabJob<'_>,
    size: f32,
    unfolder: &mut Unfolder,
) -> Option<(Vec<Piece>, Vec<Laid>)> {
    let (target, dab) = (&job.target, &job.dab);
    let (surface, model) = (target.surface, target.model);
    let toward = target.view.toward_camera(dab.world);
    let (triangle, centre) = land(surface, model, dab.world, dab.world_radius, toward)?;
    let world_of = |i: usize| {
        surface.triangles()[i]
            .points
            .map(|p| model.transform_point3(p))
    };
    let normal = facing_of(&world_of(triangle), model);
    let (across, down) = axes(job, normal)?;
    let landing = Landing {
        triangle,
        centre,
        across,
        down,
    };
    let count = unfolder
        .unfold(surface, model, &landing, dab.world_radius)
        .len();
    let mut pieces = Vec::new();
    let mut ways: Vec<Laid> = Vec::with_capacity(count);
    let turned = Mat3::from_mat4(model).inverse().transpose();
    for n in 0..count {
        let i = unfolder.triangle(n);
        // Each triangle once, with all its ways.
        if !unfolder.is_last(n) || !target.slots.contains(&surface.triangles()[i].slot) {
            continue;
        }
        let world = world_of(i);
        let normal = facing_of(&world, model);
        let through = job.brush.paints_through();
        let facing = world.map(|p| normal.dot(target.view.toward_camera(p)));
        if !through && facing.iter().all(|f| *f <= FADES.0) {
            continue;
        }
        let first = ways.len() as u32;
        ways.extend(unfolder.ways_to(i));
        let list = &ways[first as usize..];
        let mut smooth = None;
        if !through && facing.iter().any(|f| *f < 0.35) {
            let shaded = surface.shading(i).map(|n| {
                let n = (turned * n).normalize_or_zero();
                // A hard edge's own shading isn't the surface's turn.
                if n.dot(normal) > 0.8 { n } else { normal }
            });
            let sure = |n: [Vec3; 3]| {
                n.iter()
                    .zip(&world)
                    .all(|(n, p)| n.dot(target.view.toward_camera(*p)) >= FADES.1)
            };
            if !sure(shaded) || !sure([normal; 3]) {
                smooth = Some(shaded);
            }
        }
        let uvs = surface.triangles()[i].uvs;
        let whole = uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
        for shift in tile_shifts(&whole, size) {
            let texel = whole.map(|p| p + shift);
            let Some((lo, hi)) = texels_reached(list, &texel, dab) else {
                continue;
            };
            let lo = lo.max(Vec2::ZERO);
            let hi = hi.min(Vec2::splat(size - 1.0));
            if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
                continue;
            }
            pieces.push(Piece {
                world,
                normal,
                texel,
                edges: edge_lines(&texel),
                columns: (lo.x.floor() as u32, hi.x.ceil() as u32),
                rows: (lo.y.floor() as u32, hi.y.ceil() as u32),
                lay: Some(Lay {
                    ways: (first, list.len() as u32),
                    smooth,
                }),
            });
        }
    }
    Some((pieces, ways))
}

/// The box of texels a dab reaches on a triangle at `texel`, laid out in
/// each of `ways`.
fn texels_reached(ways: &[Laid], texel: &[Vec2; 3], dab: &Dab) -> Option<(Vec2, Vec2)> {
    let least = texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH);
    let most = texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH);
    let mut found: Option<(Vec2, Vec2)> = None;
    for laid in ways {
        let [a, b, c] = laid.corners;
        let lies = Mat2::from_cols(b - a, c - a);
        if lies.determinant().abs() < 1e-12 {
            continue;
        }
        // The dab's circle, as it falls on the texture: an ellipse.
        let into = Mat2::from_cols(texel[1] - texel[0], texel[2] - texel[0]) * lies.inverse();
        let middle = texel[0] - into * a;
        let reach = Vec2::new(into.row(0).length(), into.row(1).length()) * dab.world_radius
            + Vec2::splat(EDGE_REACH + 1.0);
        let (lo, hi) = (least.max(middle - reach), most.min(middle + reach));
        if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
            continue;
        }
        found = Some(match found {
            Some((l, h)) => (l.min(lo), h.max(hi)),
            None => (lo, hi),
        });
    }
    found
}
