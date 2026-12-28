//! Dabs that differ from one to the next ([decision 0349](../../../../docs/decisions/0349-better-brushes.md)):
//! each made smaller, weaker and moved off its stroke as its own number
//! says, just before it is laid. One moved off its stroke goes there along
//! the surface, straight on over every edge, so it lies as flat on the
//! shape as any other.

use super::along::axes;
use super::{DabJob, Target};
use crate::Sprout;
use crate::brush::Alignment;
use crate::form::Varied;
use crate::wrap::{Landing, facing_of, land, walk};
use glam::{Mat2, Vec2, Vec3};

/// `job` as its dab varies, and how it does. The way the dab lies in its
/// own frame goes with it.
pub(super) fn varied<'a>(job: &DabJob<'a>) -> (DabJob<'a>, Varied) {
    let brush = &job.brush;
    let by = brush.varied(job.dab.seed, job.dab.sprout);
    let mut out = *job;
    if by == Varied::NOT {
        return (out, by);
    }
    let dab = &mut out.dab;
    dab.radius *= by.size;
    dab.world_radius *= by.size;
    dab.strength *= by.strength;
    if by.place == Vec2::ZERO {
        return (out, by);
    }
    if brush.alignment == Alignment::Camera {
        // (Scattered any way, but grown from the stroke by the way it goes.)
        let place = if grows(job) {
            Vec2::from_angle(super::seen_angle(job)).rotate(by.place)
        } else {
            by.place
        };
        let to = job.dab.screen + place * job.dab.radius;
        dab.world = under(&job.target, to, job.dab.world);
        dab.screen = to;
    } else if let Some((place, across)) = along_the_surface(job, by.place) {
        dab.world = place;
        // (A dab whose way isn't known lies across the view, and is turned
        // by its angle from there.)
        if job.dab.way != Vec3::ZERO || grows(job) {
            dab.way = across;
        }
    }
    (out, by)
}

/// Whether `job`'s dab grows from its stroke.
fn grows(job: &DabJob<'_>) -> bool {
    job.dab.sprout != Sprout::None && job.brush.growing().is_some()
}

/// Where the shape lies under `spot` on screen, or, beside it, as deep as
/// `near`.
fn under(target: &Target<'_>, spot: Vec2, near: Vec3) -> Vec3 {
    let view = target.view;
    let beside = (view.screen(near)).and_then(|(_, depth)| view.unproject(spot, depth));
    let Some(beside) = beside else {
        return near;
    };
    let inverse = target.model.inverse();
    let (from, way) = if view.flat {
        (beside - view.forward * view.distance(beside), view.forward)
    } else {
        (view.eye, beside - view.eye)
    };
    let (origin, way) = (
        inverse.transform_point3(from),
        inverse.transform_vector3(way),
    );
    match target.surface.hit(origin, way) {
        Some((far, _)) => target.model.transform_point3(origin + way * far),
        None => beside,
    }
}

/// Where a dab moved by `by` (its radii, across and down in its frame) goes
/// along the surface, and which way its across lies there.
fn along_the_surface(job: &DabJob<'_>, by: Vec2) -> Option<(Vec3, Vec3)> {
    let (target, dab) = (&job.target, &job.dab);
    let (surface, model) = (target.surface, target.model);
    let toward = target.view.toward_camera(dab.world);
    let (triangle, centre) = land(surface, model, dab.world, dab.world_radius, toward)?;
    let world = surface.triangles()[triangle]
        .points
        .map(|p| model.transform_point3(p));
    let (across, down) = axes(job, facing_of(&world, model))?;
    let landing = Landing {
        triangle,
        centre,
        across,
        down,
    };
    let by = match job.brush.alignment {
        Alignment::Uv if grows(job) => on_the_texture(job, &landing, &world, by)?,
        _ => by,
    };
    let (place, across) = walk(surface, model, &landing, by * dab.world_radius);
    (place.is_finite() && across.is_finite()).then_some((place, across))
}

/// What a move by `by` (across and down in the frame of a dab laid on the
/// texture, in its radii there) is along the surface, across and down at
/// `landing` on the triangle at `world`: where the UVs are drawn out, a
/// leaf's foot stays on its stroke all the same.
fn on_the_texture(
    job: &DabJob<'_>,
    landing: &Landing,
    world: &[Vec3; 3],
    by: Vec2,
) -> Option<Vec2> {
    let uvs = job.target.surface.triangles()[landing.triangle].uvs;
    let texel = uvs.map(|uv| Vec2::new(uv.x, 1.0 - uv.y));
    let along = super::texel_way(world, &texel, landing.across)?;
    let down = super::texel_way(world, &texel, landing.down)?;
    let down = along.perp() * along.perp().dot(down).signum();
    let to = (along * by.x + down * by.y) * super::texels_per_unit(world, &texel);
    // Back onto the shape.
    let lies = Mat2::from_cols(texel[1] - texel[0], texel[2] - texel[0]);
    let shares = lies.inverse() * to;
    let moved = (world[1] - world[0]) * shares.x + (world[2] - world[0]) * shares.y;
    let out = Vec2::new(moved.dot(landing.across), moved.dot(landing.down));
    out.is_finite().then_some(out)
}

#[cfg(test)]
mod tests;
