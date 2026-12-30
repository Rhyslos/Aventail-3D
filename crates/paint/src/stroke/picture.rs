//! The picture laid over the view: what the projection brush paints
//! (decision 0186), and what a stencil lets any brush paint through
//! ([decision 0353](../../../../docs/decisions/0353-stencils-and-decals.md)).
//! It is read smoothly whether it is enlarged or shrunk
//! ([decision 0337](../../../../docs/decisions/0337-strokes-follow-the-hand.md)).

use crate::picture::{Lens, Picture};
use glam::Vec2;
use std::sync::Arc;

/// A picture laid over the view, and where it lies on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Stencil {
    picture: Picture,
    /// Where its middle lies on screen, in points from the view's top left.
    pub centre: Vec2,
    /// How many screen points one of its pixels covers.
    pub scale: f32,
    /// How far it is turned on screen, in radians, clockwise.
    pub turn: f32,
}

impl Stencil {
    /// The picture of `width` × `height` pixels `rgba` (sRGB, straight
    /// alpha, row 0 at the top); `None` if they don't fit together.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        Picture::new(width, height, rgba).map(Self::of)
    }

    /// `picture`, its middle at the view's top left, a point a pixel.
    pub fn of(picture: Picture) -> Self {
        Self {
            picture,
            centre: Vec2::ZERO,
            scale: 1.0,
            turn: 0.0,
        }
    }

    /// The picture itself.
    pub fn picture(&self) -> &Picture {
        &self.picture
    }

    /// Its width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.picture.size()
    }

    /// Its pixels, RGBA.
    pub fn rgba(&self) -> &[u8] {
        self.picture.rgba()
    }

    /// How it is read for texels `wide` points across: the same for all of
    /// them.
    pub(super) fn look(&self, wide: f32) -> Look {
        let (width, height) = self.size();
        let pixels = wide / self.scale;
        Look {
            wide,
            pixels,
            middle: Vec2::new(width as f32, height as f32) * 0.5,
            turned: (self.turn != 0.0).then(|| Vec2::from_angle(-self.turn)),
            lens: self.picture.lens(pixels),
        }
    }

    /// Whether every texel seen from `lo` to `hi` on screen, up to `wide`
    /// points across, is given the same colour however wide it is: of the
    /// picture itself, and not of its edge.
    pub(super) fn is_steady(&self, seen: (Vec2, Vec2), wide: f32) -> bool {
        self.own_pixels(seen, wide).is_some()
    }

    /// The one colour every such texel is given, if there is one.
    pub(super) fn one_colour(&self, seen: (Vec2, Vec2), wide: f32) -> Option<[u8; 4]> {
        self.picture.one_colour(self.own_pixels(seen, wide)?)
    }

    /// The box of the picture's pixels seen from `lo` to `hi` on screen by
    /// texels up to `wide` points across, if they are read as they are.
    fn own_pixels(&self, (lo, hi): (Vec2, Vec2), wide: f32) -> Option<(Vec2, Vec2)> {
        let look = self.look(wide);
        if self.scale.is_nan() || self.scale <= 0.0 || look.pixels.is_nan() || look.pixels > 1.0 {
            return None;
        }
        let place = |p: Vec2| {
            let from = p - self.centre;
            let from = look.turned.map_or(from, |turned| turned.rotate(from));
            from / self.scale + look.middle
        };
        let corners = [lo, hi, Vec2::new(lo.x, hi.y), Vec2::new(hi.x, lo.y)].map(place);
        let all = |f: fn(Vec2, Vec2) -> Vec2| corners.into_iter().reduce(f).unwrap_or(lo);
        let box_of = (all(Vec2::min), all(Vec2::max));
        let whole = (self.picture).is_well_inside(box_of, Vec2::splat(look.pixels));
        whole.then_some(box_of)
    }

    /// [`Self::at_screen`], its texel's `look` worked out.
    #[inline]
    pub(super) fn seen(&self, at: Vec2, look: &Look) -> [u8; 4] {
        if self.scale.is_nan() || self.scale <= 0.0 {
            return [0; 4];
        }
        let mut from = at - self.centre;
        if let Some(turned) = look.turned {
            from = turned.rotate(from);
        }
        let at = from / self.scale + look.middle;
        (self.picture).within_by(at, Vec2::splat(look.pixels), &look.lens)
    }

    /// Its colour at screen point `at`, for a texel `wide` points across;
    /// transparent outside it.
    pub fn at_screen(&self, at: Vec2, wide: f32) -> [u8; 4] {
        self.seen(at, &self.look(wide))
    }

    /// Its colour at `uv` when it is stretched over the texture square
    /// (painting flat in the UV Editor), for a texel `wide` texture widths
    /// across; `u` and `v` from 0 to 1, v up.
    pub fn at_uv(&self, uv: Vec2, wide: f32) -> [u8; 4] {
        let (width, height) = self.size();
        let size = Vec2::new(width as f32, height as f32);
        self.picture.read(
            Vec2::new(uv.x, 1.0 - uv.y) * size,
            size.max_element() * wide,
        )
    }
}

/// How a stencil is read for texels of one width.
#[derive(Debug, Clone)]
pub(super) struct Look {
    /// That width, in screen points and in the picture's pixels.
    wide: f32,
    pixels: f32,
    /// The picture's middle, and how far it is turned.
    middle: Vec2,
    turned: Option<Vec2>,
    lens: Lens,
}

impl Look {
    pub(super) fn is_for(&self, wide: f32) -> bool {
        self.wide == wide
    }
}

/// A stencil: a picture any brush paints through. Light parts let the paint
/// through, dark and see-through parts stop it, and so does everything
/// beside the picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Through {
    /// The picture, where it lies.
    pub stencil: Arc<Stencil>,
    /// Turned round: dark parts let the paint through, and light ones stop
    /// it. See-through parts and what lies beside the picture still do.
    pub turned_round: bool,
}

impl Through {
    /// How much paint it lets through to a texel seen at a place on screen,
    /// so many points across, or (`None`) to the texel at `uv`, `wide`
    /// texture widths across: 0 to 1.
    pub fn lets(&self, screen: Option<(Vec2, f32)>, uv: Vec2, wide: f32) -> f32 {
        self.of(match screen {
            Some((at, wide)) => self.stencil.at_screen(at, wide),
            None => self.stencil.at_uv(uv, wide),
        })
    }

    /// How much paint a place of this colour lets through.
    pub(super) fn of(&self, [r, g, b, a]: [u8; 4]) -> f32 {
        // As light as a brush tip's picture is.
        let light = 0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b);
        let light = (light / 255.0).clamp(0.0, 1.0);
        let light = if self.turned_round {
            1.0 - light
        } else {
            light
        };
        light * f32::from(a) / 255.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks(side: u32) -> Stencil {
        let pixel = |i: u32| {
            if (i % side + i / side).is_multiple_of(2) {
                [250, 0, 0, 255]
            } else {
                [0, 0, 250, 255]
            }
        };
        Stencil::new(side, side, (0..side * side).flat_map(pixel).collect()).unwrap()
    }

    #[test]
    fn an_enlarged_picture_runs_from_pixel_to_pixel() {
        let mut picture = checks(4);
        picture.scale = 10.0;
        // The middle of a pixel is that pixel.
        assert_eq!(
            picture.at_screen(Vec2::new(5.0, 5.0), 1.0),
            [250, 0, 0, 255]
        );
        // Between two: half and half.
        let [r, _, b, a] = picture.at_screen(Vec2::new(0.0, 5.0), 1.0);
        assert!(r.abs_diff(125) <= 1 && b.abs_diff(125) <= 1 && a == 255);
        // Outside it, nothing; at its edge, half there.
        assert_eq!(picture.at_screen(Vec2::new(60.0, 0.0), 1.0)[3], 0);
        assert!(picture.at_screen(Vec2::new(20.0, 5.0), 1.0)[3].abs_diff(128) <= 1);
    }

    #[test]
    fn a_shrunk_picture_is_its_average() {
        let picture = checks(64);
        for i in 0..20 {
            let at = Vec2::new(i as f32 - 10.0, 0.3 * i as f32);
            let [r, _, b, _] = picture.at_screen(at, 8.0);
            assert!(r.abs_diff(125) <= 2 && b.abs_diff(125) <= 2, "{r} {b}");
        }
        let [r, ..] = picture.at_uv(Vec2::splat(0.5), 1.0);
        assert!(r.abs_diff(125) <= 2);
    }

    #[test]
    fn odd_pictures_are_refused_or_read_safely() {
        assert!(Stencil::new(0, 4, Vec::new()).is_none());
        assert!(Stencil::new(4, 4, vec![0; 3]).is_none());
        assert!(Stencil::new(u32::MAX, u32::MAX, Vec::new()).is_none());
        let mut picture = Stencil::new(5, 3, vec![255; 60]).unwrap();
        assert_eq!(picture.at_screen(Vec2::ZERO, f32::NAN), [255; 4]);
        assert_eq!(picture.at_screen(Vec2::splat(f32::NAN), 1.0), [0; 4]);
        assert_eq!(picture.at_uv(Vec2::splat(0.5), 1e9), [255; 4]);
        picture.scale = 0.0;
        assert_eq!(picture.at_screen(Vec2::ZERO, 1.0), [0; 4]);
    }

    #[test]
    fn a_turned_picture_is_read_turned() {
        // Red left, blue right; a quarter turn clockwise puts red on top.
        let two = [[250, 0, 0, 255], [0, 0, 250, 255]].concat();
        let mut picture = Stencil::new(2, 1, two).unwrap();
        (picture.scale, picture.centre) = (10.0, Vec2::splat(50.0));
        assert_eq!(picture.at_screen(Vec2::new(45.0, 50.0), 0.1)[0], 250);
        picture.turn = std::f32::consts::FRAC_PI_2;
        let (top, bottom) = (Vec2::new(50.0, 45.0), Vec2::new(50.0, 55.0));
        assert_eq!(picture.at_screen(top, 0.1)[0], 250);
        assert_eq!(picture.at_screen(bottom, 0.1)[2], 250);
        assert_eq!(picture.at_screen(Vec2::new(41.0, 50.0), 0.1)[3], 0);
    }

    #[test]
    fn a_stencil_lets_paint_through_its_light_parts() {
        // White, black, half grey, and white but see-through.
        let pixels = [
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [128, 128, 128, 255],
            [255, 255, 255, 0],
        ];
        let mut stencil = Stencil::new(4, 1, pixels.concat()).unwrap();
        stencil.scale = 10.0;
        let mut through = Through {
            stencil: Arc::new(stencil),
            turned_round: false,
        };
        let lets = |t: &Through, x: f32| t.lets(Some((Vec2::new(x, 0.0), 0.1)), Vec2::ZERO, 0.0);
        let all = |t: &Through| [-15.0, -5.0, 5.0, 15.0, 30.0].map(|x| lets(t, x));
        let near = |a: [f32; 5], b: [f32; 5]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
        assert!(near(all(&through), [1.0, 0.0, 0.5, 0.0, 0.0]));
        through.turned_round = true;
        assert!(near(all(&through), [0.0, 1.0, 0.5, 0.0, 0.0]));
        // On the texture it lies over the whole square.
        let at = through.lets(None, Vec2::new(0.375, 0.5), 0.001);
        assert!((at - 1.0).abs() < 0.01, "{at}");
        assert_eq!(lets(&through, f32::NAN), 0.0);
    }
}
