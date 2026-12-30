//! Making a decal's pixels
//! ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)):
//! the surface round its middle is laid out flat, as for a dab laid along
//! the surface ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)),
//! and each texel reads its place on the picture. So it bends over edges
//! and round curves as a sticker does, and runs on over UV seams.

use super::ready::{Ready, With, ready, shared_out};
use super::{Dab, DabJob, Frame, Piece, StrokeCanvas, Target, visit};
use crate::brush::{Alignment, Brush, BrushKind, Laying};
use crate::decal::Decal;
use crate::image::Image;
use crate::surface::PaintSurface;
use crate::wrap::Unfolder;
use glam::Vec2;

/// The pixels of `decal` on `surface`, the shape it lies on, on the slots
/// `slots` that hold its material, in a texture `size` pixels across: the
/// rest see-through. `None` for a size out of range, or a shape without
/// polygons.
pub fn decal_image(
    decal: &Decal,
    surface: &PaintSurface,
    slots: &[u32],
    size: u32,
) -> Option<Image> {
    let image = Image::new(size)?;
    let standing = decal.standing(surface)?;
    let reach = decal.half.length();
    // Looked at straight on, a point a centimetre.
    let view = crate::resize::flat_view(standing.centre, standing.normal, reach, false);
    let (screen, _) = view.screen(standing.centre)?;
    let brush = Brush {
        // (A kind that lays its dabs on every side of a shape, along the
        // surface: a decal goes round to where its view doesn't see.)
        kind: BrushKind::SeamBlend,
        alignment: match decal.flat {
            true => Alignment::Planar,
            false => Alignment::Wrap,
        },
        radius: reach,
        ..Brush::default()
    };
    let job = DabJob {
        target: Target {
            surface,
            slots,
            model: decal.space(),
            view: &view,
            depth: None,
        },
        brush,
        dab: Dab {
            screen,
            world: standing.centre,
            radius: reach,
            world_radius: reach,
            strength: 1.0,
            angle: 0.0,
            way: standing.across,
            seed: 0,
            lean: Vec2::ZERO,
            mirrored: false,
            gone: 0.0,
            sprout: crate::Sprout::None,
        },
        laying: Laying::Fine,
    };
    let mut ready = ready(&job, size as f32, &mut Unfolder::default(), With::default());
    if standing.inside_out {
        // (Laid across, it stops where the surface turns from it.)
        ready.pieces.iter_mut().for_each(|p| p.normal = -p.normal);
    }
    let (Some(first), Some(last)) = (
        ready.pieces.iter().map(|p| p.rows.0).min(),
        ready.pieces.iter().map(|p| p.rows.1).max(),
    ) else {
        return Some(image);
    };
    let texels = (ready.pieces.iter())
        .map(|p| u64::from(p.columns.1 - p.columns.0 + 1) * u64::from(p.rows.1 - p.rows.0 + 1))
        .sum();
    let (width, height) = decal.picture.size();
    let side = Vec2::new(width as f32, height as f32);
    let per_unit = side / (decal.half * 2.0);
    // Each texel once, in the picture's own colour.
    let lays = Brush {
        kind: BrushKind::Paint,
        flow: 1.0,
        ..Brush::default()
    };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut canvas = StrokeCanvas::new(image);
    shared_out(&mut canvas, (first, last), (texels, cores), &|band| {
        for piece in &ready.pieces {
            let rows = (band.rows.clone(), 1);
            let wide = per_unit * texel_across(piece, &ready);
            let skip = |band: &super::Band<'_>, x, y| band.covered(x, y) >= 1.0;
            visit(
                band,
                rows,
                (piece, super::sure::Sure::default()),
                &ready,
                skip,
                |band, t| {
                    let place = t.offset * per_unit + side * 0.5;
                    let [r, g, b, a] = decal.picture.within(place, wide);
                    let a = f32::from(a) * t.share;
                    if a > 0.0 {
                        let color = [f32::from(r), f32::from(g), f32::from(b), a];
                        band.cover_at(t.x, t.y, 1.0, (&lays, color), None);
                    }
                },
            );
        }
    });
    Some(canvas.image().clone())
}

/// How far a texel of `piece` reaches across the picture and down it, in
/// centimetres: not alike on a texture that is stretched one way there, where
/// the picture's edges would else be soft one way and ragged the other.
fn texel_across(piece: &Piece, ready: &Ready<'_>) -> Vec2 {
    let corners = match (&ready.frame, &piece.lay) {
        (Frame::Surface { across, down, .. }, _) => {
            piece.world.map(|p| Vec2::new(p.dot(*across), p.dot(*down)))
        }
        (_, Some(lay)) => match ready.ways.get(lay.ways.0 as usize) {
            Some(laid) => laid.corners,
            None => return Vec2::splat(piece.texel_size),
        },
        _ => return Vec2::splat(piece.texel_size),
    };
    let ([a, b, c], [p, q, r]) = (piece.texel, corners);
    let (along, beside) = (b - a, c - a);
    let area = along.perp_dot(beside);
    if area.abs() < 1e-14 {
        return Vec2::splat(piece.texel_size);
    }
    // What a step of a texel to the right, and one down, is on the picture.
    let right = ((q - p) * beside.y - (r - p) * along.y) / area;
    let below = ((r - p) * along.x - (q - p) * beside.x) / area;
    let reach = Vec2::new(
        Vec2::new(right.x, below.x).length(),
        Vec2::new(right.y, below.y).length(),
    );
    if reach.is_finite() {
        reach
    } else {
        Vec2::splat(piece.texel_size)
    }
}
