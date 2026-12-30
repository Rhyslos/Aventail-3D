//! Dabs laid along the surface: the Wrap alignment
//! ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)). The
//! surface round the dab is laid out flat ([`crate::wrap`]), and each
//! texel's distance from the middle measured on it.

use super::ready::With;
use super::{DabJob, EDGE_REACH, Piece, Target, edge_lines};
use crate::surface::{closest_on_triangle, tile_shifts};
use crate::wrap::{Laid, Landing, Unfolder, facing_of, land};
use glam::{Mat2, Mat3, Vec2, Vec3};

/// Where a dab laid on the surface stops taking on places turned from the
/// camera: none below the first (about 88° from straight on), all
/// from the second (about 85°). Below 90° at all because a shape's outline
/// is made of flat facets: some near it face the camera and some don't,
/// and paint going by which would end in steps.
const FADES: (f32, f32) = (0.035, 0.087);

/// How much of such a dab a place facing the camera by `facing` (1
/// straight on, 0 edge-on) takes.
pub(super) fn share_seen(facing: f32) -> f32 {
    let t = ((facing - FADES.0) / (FADES.1 - FADES.0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How a piece laid along the surface lies: its first way in the dab's
/// list, and how many follow on from it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lay {
    pub(super) ways: (u32, u32),
}

/// How paint fades where a piece turns from the camera, by which way its
/// corners face: smooth across soft edges, so the paint thins evenly round
/// a curve and not facet by facet.
#[derive(Debug, Clone, Copy)]
pub(super) enum Fade {
    /// It takes the paint in full.
    None,
    /// Only right at the shape's outline ([`share_seen`]).
    AtTheOutline([Vec3; 3]),
    /// The more, the further it is turned (a dab seen from the camera).
    Turned([Vec3; 3]),
    /// The same, by the flat triangle: strokes from before decision 0333.
    Facets,
}

/// Which way the corners of triangle `i` face, in the world, as they are
/// shaded; its own facing, `normal`, across a hard edge or where the
/// shading leans too far to be the surface's own turn.
pub(super) fn smooth(target: &Target<'_>, i: usize, normal: Vec3) -> [Vec3; 3] {
    let turned = Mat3::from_mat4(target.model).inverse().transpose();
    target.surface.shading(i).map(|n| {
        let n = (turned * n).normalize_or_zero();
        if n.dot(normal) > 0.8 { n } else { normal }
    })
}

/// How a dab laid on the surface fades on triangle `i`, at `world` and
/// facing `normal`.
pub(super) fn fade_of(target: &Target<'_>, i: usize, world: &[Vec3; 3], normal: Vec3) -> Fade {
    let facing = |n: Vec3, p: &Vec3| n.dot(target.view.toward_camera(*p));
    // Well clear of the outline whichever way it is shaded: most are.
    if world.iter().all(|p| facing(normal, p) > 0.75) {
        return Fade::None;
    }
    let shaded = smooth(target, i, normal);
    let clear = |(n, p): (&Vec3, &Vec3)| facing(*n, p) >= FADES.1 && facing(normal, p) > 0.0;
    if shaded.iter().zip(world).all(clear) {
        Fade::None
    } else {
        Fade::AtTheOutline(shaded)
    }
}

/// Which way a dab laid flat on the surface faces: as the triangle under
/// its middle does, or, where those are small beside the dab, as the
/// surface round the middle does on average, the nearer the more.
pub(super) fn facing(job: &DabJob<'_>, pieces: &[Piece]) -> Option<Vec3> {
    let dab = &job.dab;
    let near = |p: &Piece| {
        let (place, _) = closest_on_triangle(dab.world, &p.world);
        place.distance(dab.world)
    };
    let toward = job.target.view.toward_camera(dab.world);
    let mut under: Option<(f32, &Piece)> = None;
    for piece in pieces {
        // Of two as near (either side of an edge) the one whose own flat
        // the middle lies in.
        let off = (dab.world - piece.world[0]).dot(piece.normal).abs();
        let gap = near(piece) + off * 0.01;
        if gap.is_finite() && under.is_none_or(|u| gap < u.0) {
            under = Some((gap, piece));
        }
    }
    let under = under?.1;
    let [a, b, c] = under.world;
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let mut normal = under.normal;
    if longest < dab.world_radius * 0.5 {
        let round = dab.world_radius * 0.5;
        let sum: Vec3 = pieces
            .iter()
            .map(|p| {
                let area = (p.world[1] - p.world[0])
                    .cross(p.world[2] - p.world[0])
                    .length();
                p.normal * area.min(round * round) * (1.0 - near(p) / round).max(0.0)
            })
            .sum();
        normal = sum.try_normalize().unwrap_or(normal);
    }
    if normal.dot(toward) < 0.0 {
        normal = -normal;
    }
    normal.try_normalize()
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
/// a texture `size` texels across, worked out `with` what is known. `None` when the
/// dab lies on no surface.
pub(super) fn pieces_along(
    job: &DabJob<'_>,
    size: f32,
    unfolder: &mut Unfolder,
    with: &With<'_>,
) -> Option<Along> {
    let (target, dab) = (&job.target, &job.dab);
    let (surface, model) = (target.surface, target.model);
    let toward = target.view.toward_camera(dab.world);
    let (triangle, centre) = land(surface, model, dab.world, dab.world_radius, toward)?;
    let world_of = |i: usize| {
        surface.triangles()[i]
            .points
            .map(|p| model.transform_point3(p))
    };
    // How far the dab reaches goes by how wide the texels are there.
    let uvs = surface.triangles()[triangle].uvs.map(|uv| uv * size);
    let reach = super::reach_of(job, super::texel_size(&world_of(triangle), &uvs));
    let normal = facing_of(&world_of(triangle), model);
    let (across, down) = axes(job, normal)?;
    let landing = Landing {
        triangle,
        centre,
        across,
        down,
    };
    if with.is_spent(target, centre, reach) {
        return Some(Along {
            reach,
            ..Along::default()
        });
    }
    let count = unfolder.unfold(surface, model, &landing, reach).len();
    // Each triangle once, with all its ways, but those the stroke can lay
    // nothing more on.
    let list: Vec<usize> = (0..count)
        .filter(|n| unfolder.is_last(*n))
        .map(|n| unfolder.triangle(n))
        .filter(|i| !with.left_out(*i) && target.slots.contains(&surface.triangles()[*i].slot))
        .collect();
    let on = On {
        job,
        size,
        reach,
        unfolder,
    };
    let full = |texel: f32| with.full.map_or(0.0, |full| full.of(texel));
    let threads = with.cores.min(list.len() / SOME_TRIANGLES).max(1);
    let share = list.len().div_ceil(threads).max(1);
    let mut parts = std::thread::scope(|scope| {
        let mut parts = list.chunks(share);
        let first = parts.next().unwrap_or_default();
        let others: Vec<_> = parts
            .map(|part| (part, scope.spawn(|| on.pieces(part, &full))))
            .collect();
        let mut all = vec![on.pieces(first, &full)];
        all.extend(others.into_iter().map(|(part, work)| {
            // (One that went wrong is worked out here, where a panic is
            // dealt with as any other.)
            work.join().unwrap_or_else(|_| on.pieces(part, &full))
        }));
        all.into_iter()
    });
    let mut out = parts.next().unwrap_or_default();
    for mut part in parts {
        let from = out.ways.len() as u32;
        for piece in &mut part.pieces {
            if let Some(lay) = &mut piece.lay {
                lay.ways.0 += from;
            }
        }
        out.pieces.append(&mut part.pieces);
        out.ways.append(&mut part.ways);
        out.away.append(&mut part.away);
    }
    out.reach = reach;
    Some(out)
}

/// Fewer triangles than this under a dab aren't worth a thread.
const SOME_TRIANGLES: usize = 2_000;

/// What a dab laid along the surface reaches.
#[derive(Default)]
pub(super) struct Along {
    /// The triangles, ready to paint, and every way there.
    pub(super) pieces: Vec<Piece>,
    pub(super) ways: Vec<Laid>,
    /// Those turned away all over: nothing of the stroke lands there.
    pub(super) away: Vec<u32>,
    /// How far the dab reaches.
    pub(super) reach: f32,
}

/// A dab whose surface is laid out.
struct On<'a> {
    job: &'a DabJob<'a>,
    size: f32,
    reach: f32,
    unfolder: &'a Unfolder,
}

impl On<'_> {
    /// `triangles` ready to paint, `full` saying how far the dab's full part
    /// goes for texels of a width.
    fn pieces(&self, triangles: &[usize], full: &dyn Fn(f32) -> f32) -> Along {
        let (job, size, reach) = (self.job, self.size, self.reach);
        let target = &job.target;
        let (surface, model) = (target.surface, target.model);
        let mut out = Along::default();
        for &i in triangles {
            let world = surface.triangles()[i]
                .points
                .map(|p| model.transform_point3(p));
            let normal = facing_of(&world, model);
            let through = job.brush.paints_through();
            // Turned away at its three corners, it is turned away all over.
            let away = |p: &Vec3| normal.dot(target.view.toward_camera(*p)) <= 0.0;
            if !through && world.iter().all(away) {
                out.away.push(i as u32);
                continue;
            }
            let first = out.ways.len() as u32;
            out.ways.extend(self.unfolder.ways_to(i));
            let list = &out.ways[first as usize..];
            let fade = if through {
                Fade::None
            } else {
                fade_of(target, i, &world, normal)
            };
            let uvs = surface.triangles()[i].uvs;
            let whole = uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
            for shift in tile_shifts(&whole, size) {
                let texel = whole.map(|p| p + shift);
                let Some((lo, hi)) = texels_reached(list, &texel, reach) else {
                    continue;
                };
                let lo = lo.max(Vec2::ZERO);
                let hi = hi.min(Vec2::splat(size - 1.0));
                if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
                    continue;
                }
                let texel_size = super::texel_size(&world, &texel);
                out.pieces.push(Piece {
                    triangle: i as u32,
                    full: super::sure::is_full(list, texel_size, full(texel_size)),
                    world,
                    normal,
                    texel,
                    texel_size,
                    edges: edge_lines(&texel),
                    columns: (lo.x.floor() as u32, hi.x.ceil() as u32),
                    rows: (lo.y.floor() as u32, hi.y.ceil() as u32),
                    lay: Some(Lay {
                        ways: (first, list.len() as u32),
                    }),
                    fade,
                });
            }
        }
        out
    }
}

/// The box of texels a dab reaching `reach` covers on a triangle at `texel`, laid out in
/// each of `ways`.
fn texels_reached(ways: &[Laid], texel: &[Vec2; 3], reach: f32) -> Option<(Vec2, Vec2)> {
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
        let far = Vec2::new(into.row(0).length(), into.row(1).length()) * reach
            + Vec2::splat(EDGE_REACH + 1.0);
        let (lo, hi) = (least.max(middle - far), most.min(middle + far));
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
