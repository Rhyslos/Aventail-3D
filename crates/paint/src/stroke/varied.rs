//! Dabs that differ from one to the next ([decision 0349](../../../../docs/decisions/0349-better-brushes.md)):
//! each made smaller, weaker and moved off its stroke as its own number
//! says, just before it is laid. One moved off its stroke goes there along
//! the surface, straight on over every edge, so it lies as flat on the
//! shape as any other.

use super::along::axes;
use super::{DabJob, Target};
use crate::brush::Alignment;
use crate::form::Varied;
use crate::wrap::{Landing, facing_of, land, walk};
use glam::{Vec2, Vec3};

/// `job` as its dab varies, and how it does. The way the dab lies in its
/// own frame goes with it.
pub(super) fn varied<'a>(job: &DabJob<'a>) -> (DabJob<'a>, Varied) {
    let brush = &job.brush;
    let by = brush.form.vary.of(brush.kind, brush.seed, job.dab.seed);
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
        let to = job.dab.screen + by.place * job.dab.radius;
        dab.world = under(&job.target, to, job.dab.world);
        dab.screen = to;
    } else if let Some((place, across)) = along_the_surface(job, by.place) {
        dab.world = place;
        // (A dab whose way isn't known lies across the view, and is turned
        // by its angle from there.)
        if job.dab.way != Vec3::ZERO {
            dab.way = across;
        }
    }
    (out, by)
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
    let (place, across) = walk(surface, model, &landing, by * dab.world_radius);
    (place.is_finite() && across.is_finite()).then_some((place, across))
}

#[cfg(test)]
mod tests;
