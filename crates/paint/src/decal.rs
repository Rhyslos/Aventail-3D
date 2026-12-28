//! Decals: pictures laid on a shape like stickers, which can still be
//! moved, turned and sized
//! ([decision 0353](../../../docs/decisions/0353-stencils-and-decals.md)).
//! A decal's layer keeps its settings and is made again from them on the
//! shape ([`crate::decal_image`]).

use crate::picture::Picture;
use crate::surface::PaintSurface;
use crate::wrap::{facing_of, land};
use glam::{Mat4, Vec2, Vec3};

/// The smallest and biggest half a decal is wide or high, in centimetres.
pub const HALF_RANGE: (f32, f32) = (1e-3, 1e6);

/// A picture on a shape.
#[derive(Debug, Clone, PartialEq)]
pub struct Decal {
    /// The picture.
    pub picture: Picture,
    /// The object it lies on, by its id.
    pub object: u64,
    /// Where its middle lies, in the object's own space.
    pub at: Vec3,
    /// Which way the surface faces there, and which way the picture's right
    /// points along it: unit length, as the object lies with its size
    /// (`scale`) but not its turn.
    pub normal: Vec3,
    /// See `normal`.
    pub across: Vec3,
    /// Half its width and height along the surface, in centimetres.
    pub half: Vec2,
    /// The object's own scale when it was laid: it is as wide and high as
    /// `half` says on an object that size, and is stretched with it after.
    pub scale: Vec3,
    /// Whether it lies flat over the surface, over gaps and separate parts,
    /// and stops where that turns away; otherwise it is wrapped round it,
    /// over every edge, as far as the surface goes on.
    pub flat: bool,
}

/// Where a decal lies: its middle and its axes, the object at its size
/// ([`Decal::scale`]) but not turned or moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    /// Its middle, on the surface.
    pub centre: Vec3,
    /// Which way the surface faces there.
    pub normal: Vec3,
    /// The picture's right along the surface.
    pub across: Vec3,
    /// The picture's bottom along the surface.
    pub down: Vec3,
    /// Whether the polygon there faces the other way, as on a model whose
    /// polygons face inwards.
    pub inside_out: bool,
}

impl Standing {
    /// One at `centre` of a surface facing `normal`, its right as near
    /// `across` as lies on it.
    pub fn at(centre: Vec3, normal: Vec3, across: Vec3) -> Option<Self> {
        let normal = normal.try_normalize()?;
        let across = (across - normal * across.dot(normal))
            .try_normalize()
            .unwrap_or_else(|| normal.any_orthonormal_vector());
        centre.is_finite().then(|| Self {
            centre,
            normal,
            across,
            down: across.cross(normal),
            inside_out: false,
        })
    }
}

impl Decal {
    /// Whether its numbers are real and in range.
    pub fn is_valid(&self) -> bool {
        let unit = |v: Vec3| v.is_finite() && (v.length() - 1.0).abs() < 1e-3;
        let (least, most) = HALF_RANGE;
        self.at.is_finite()
            && unit(self.normal)
            && unit(self.across)
            && self.half.is_finite()
            && self.half.cmpge(Vec2::splat(least)).all()
            && self.half.cmple(Vec2::splat(most)).all()
            && self.scale.is_finite()
            && self.scale.abs().min_element() > 0.0
    }

    /// `half` within [`HALF_RANGE`].
    pub fn usable_half(half: Vec2) -> Vec2 {
        let (least, most) = HALF_RANGE;
        half.clamp(Vec2::splat(least), Vec2::splat(most))
    }

    /// The object at its size, from its own space.
    pub fn space(&self) -> Mat4 {
        Mat4::from_scale(self.scale)
    }

    /// The same decal as it looks on its object at `scale`: one stretched
    /// with its object is as big as it was stretched to.
    pub fn rescaled(&self, scale: Vec3) -> Self {
        let by = scale / self.scale;
        if !by.is_finite() || by == Vec3::ONE {
            return self.clone();
        }
        let down = self.across.cross(self.normal);
        // A facing goes the other way about, to stay square to the surface.
        let normal = (self.normal / by).try_normalize();
        let across = (self.across * by).try_normalize();
        Self {
            normal: normal.filter(|n| n.is_finite()).unwrap_or(self.normal),
            across: across.unwrap_or(self.across),
            half: Self::usable_half(
                self.half * Vec2::new((self.across * by).length(), (down * by).length()),
            ),
            scale,
            ..self.clone()
        }
    }

    /// Where it lies on `surface` as that is now: where it was laid, or the
    /// nearest place, if the shape has changed there. `None` for a shape
    /// without polygons.
    pub fn standing(&self, surface: &PaintSurface) -> Option<Standing> {
        let space = self.space();
        let at = space.transform_point3(self.at);
        let little = self.half.length() * 0.05;
        let (triangle, centre) = match land(surface, space, at, little, self.normal) {
            Some(landed) => landed,
            None => {
                // (Any slot: a decal is cut where another material begins.)
                let mut slots: Vec<u32> = surface.triangles().iter().map(|t| t.slot).collect();
                slots.sort_unstable();
                slots.dedup();
                let (i, weights) = surface.closest(self.at, &slots)?;
                let [a, b, c] = surface.triangles()[i].points;
                let place = a * weights[0] + b * weights[1] + c * weights[2];
                (i, space.transform_point3(place))
            }
        };
        let world = surface.triangles()[triangle]
            .points
            .map(|p| space.transform_point3(p));
        // On the side it was laid on, whichever way the polygon there faces.
        let facing = facing_of(&world, space);
        let inside_out = facing.dot(self.normal) < 0.0;
        let side = if inside_out { -facing } else { facing };
        let standing = Standing::at(centre, side, self.across)?;
        Some(Standing {
            inside_out,
            ..standing
        })
    }
}

#[cfg(test)]
mod tests;
