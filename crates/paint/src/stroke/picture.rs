//! The picture the projection brush paints (decision 0186), read smoothly
//! whether it is enlarged or shrunk ([decision 0337](../../../../docs/decisions/0337-strokes-follow-the-hand.md)).

use super::{premultiplied, straight};
use glam::{Vec2, Vec4};
use std::sync::Arc;

/// A picture's pixels, in one of its sizes.
#[derive(Debug, Clone, PartialEq)]
struct Pixels {
    width: u32,
    height: u32,
    /// RGBA (sRGB, straight alpha), row 0 at the top.
    rgba: Arc<Vec<u8>>,
}

impl Pixels {
    /// A pixel, colour multiplied by coverage; past an edge, the one
    /// there.
    fn at(&self, x: i64, y: i64) -> Vec4 {
        let x = x.clamp(0, i64::from(self.width) - 1);
        let y = y.clamp(0, i64::from(self.height) - 1);
        let i = (y as usize * self.width as usize + x as usize) * 4;
        match self.rgba.get(i..i + 4) {
            Some(p) => premultiplied([p[0], p[1], p[2], p[3]]),
            None => Vec4::ZERO,
        }
    }

    /// Between the four pixels round `p` (in pixels).
    fn smooth(&self, p: Vec2) -> Vec4 {
        let p = p - 0.5;
        let corner = p.floor();
        let t = p - corner;
        let (x, y) = (corner.x as i64, corner.y as i64);
        let top = self.at(x, y).lerp(self.at(x + 1, y), t.x);
        let bottom = self.at(x, y + 1).lerp(self.at(x + 1, y + 1), t.x);
        top.lerp(bottom, t.y)
    }

    /// The same picture half as wide and high.
    fn halved(&self) -> Self {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (i64::from(x) * 2, i64::from(y) * 2);
                let row = |y: i64| self.at(x, y) + self.at(x + 1, y);
                let sum = row(y) + row(y + 1);
                rgba.extend(straight(sum * 0.25).map(|v| v.round().clamp(0.0, 255.0) as u8));
            }
        }
        Self {
            width,
            height,
            rgba: Arc::new(rgba),
        }
    }
}

/// A picture laid over the view for projection painting (decision 0186):
/// its pixels and where it lies on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Stencil {
    /// The picture, then ever smaller copies of it, each half the last.
    sizes: Arc<Vec<Pixels>>,
    /// Where its middle lies on screen, in points from the view's top left.
    pub centre: Vec2,
    /// How many screen points one of its pixels covers.
    pub scale: f32,
}

impl Stencil {
    /// The picture of `width` × `height` pixels `rgba` (sRGB, straight
    /// alpha, row 0 at the top); `None` if they don't fit together.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Option<Self> {
        let count = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        if count == 0 || rgba.len() != count {
            return None;
        }
        let mut sizes = vec![Pixels {
            width,
            height,
            rgba: Arc::new(rgba),
        }];
        while let Some(last) = sizes.last()
            && last.width.max(last.height) > 1
        {
            let half = last.halved();
            sizes.push(half);
        }
        Some(Self {
            sizes: Arc::new(sizes),
            centre: Vec2::ZERO,
            scale: 1.0,
        })
    }

    /// Its width and height in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.sizes.first().map_or((0, 0), |p| (p.width, p.height))
    }

    /// Its pixels, RGBA.
    pub fn rgba(&self) -> &[u8] {
        self.sizes.first().map_or(&[], |p| &p.rgba)
    }

    /// Its colour at screen point `at`, for a texel `wide` points across;
    /// transparent outside it.
    pub fn at_screen(&self, at: Vec2, wide: f32) -> [u8; 4] {
        if self.scale.is_nan() || self.scale <= 0.0 {
            return [0; 4];
        }
        let (width, height) = self.size();
        let middle = Vec2::new(width as f32, height as f32) * 0.5;
        let (p, wide) = ((at - self.centre) / self.scale + middle, wide / self.scale);
        // Its own edge smoothed over the texel, as a brush's is.
        let within = |p: f32, side: u32| {
            let far = (p - side as f32 * 0.5).abs();
            crate::brush::edge(far, side as f32 * 0.5, side as f32 * 0.5, wide.max(1e-6))
        };
        let shown = within(p.x, width) * within(p.y, height);
        if shown.is_nan() || shown <= 0.0 {
            return [0; 4];
        }
        let [r, g, b, a] = self.read(p, wide);
        [r, g, b, (f32::from(a) * shown).round() as u8]
    }

    /// Its colour at `uv` when it is stretched over the texture square
    /// (painting flat in the UV Editor), for a texel `wide` texture widths
    /// across; `u` and `v` from 0 to 1, v up.
    pub fn at_uv(&self, uv: Vec2, wide: f32) -> [u8; 4] {
        let (width, height) = self.size();
        let size = Vec2::new(width as f32, height as f32);
        self.read(
            Vec2::new(uv.x, 1.0 - uv.y) * size,
            size.max_element() * wide,
        )
    }

    /// Its colour at pixel `p`, over `wide` pixels: between the pixels, of
    /// a smaller copy when that is more than one, so that a shrunk picture
    /// shows no patterns of its own.
    fn read(&self, p: Vec2, wide: f32) -> [u8; 4] {
        if !p.is_finite() || self.sizes.is_empty() {
            return [0; 4];
        }
        let level = if wide.is_finite() {
            wide.max(1.0).log2()
        } else {
            0.0
        };
        let level = level.min(self.sizes.len() as f32 - 1.0);
        let of = |level: usize| {
            let pixels = &self.sizes[level.min(self.sizes.len() - 1)];
            pixels.smooth(p / (1u32 << level.min(31)) as f32)
        };
        let low = level.floor();
        let mut out = of(low as usize);
        if level > low {
            out = out.lerp(of(low as usize + 1), level - low);
        }
        straight(out).map(|v| v.round().clamp(0.0, 255.0) as u8)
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
}
