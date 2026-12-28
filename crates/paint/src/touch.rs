//! Touching up a smart mask by hand ([decision 0356](../../../docs/decisions/0356-touching-up-smart-masks.md)):
//! what is painted on it is kept apart from what is made from its settings
//! and laid over that, so it stays when the mask is made again.

use crate::image::{Image, TILE_BYTES};
use crate::set::Mask;
use std::sync::Arc;

/// A smart mask's two halves. [`Mask::image`] is the one laid over the
/// other: what shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Touch {
    /// The mask as made from its settings.
    pub made: Image,
    /// What was painted on it.
    pub painted: Image,
}

/// Texel `painted` over texel `made`, both with straight alpha.
fn over(made: &[u8], painted: &[u8]) -> [u8; 4] {
    let (Ok(m), Ok(p)) = (<[u8; 4]>::try_from(made), <[u8; 4]>::try_from(painted)) else {
        return [0; 4];
    };
    match p[3] {
        0 => m,
        255 => p,
        _ => {
            let (a, under) = (f32::from(p[3]) / 255.0, f32::from(m[3]) / 255.0);
            let left = under * (1.0 - a);
            let all = a + left;
            let mix = |i: usize| (f32::from(p[i]) * a + f32::from(m[i]) * left) / all;
            [mix(0), mix(1), mix(2), all * 255.0].map(|v| v.round() as u8)
        }
    }
}

impl Touch {
    /// Tile `index` as it shows.
    fn tile(&self, index: usize) -> Option<crate::Tile> {
        let (made, painted) = (self.made.tile(index), self.painted.tile(index));
        let (Some(made), Some(painted)) = (made, painted) else {
            return painted.or(made).cloned();
        };
        let mut out = Vec::with_capacity(TILE_BYTES);
        for (m, p) in made.chunks_exact(4).zip(painted.chunks_exact(4)) {
            out.extend(over(m, p));
        }
        Some(Arc::new(out))
    }

    /// All of it as it shows.
    pub fn shown(&self) -> Image {
        let mut out = self.made.clone();
        for index in 0..out.tile_count() {
            if self.painted.tile(index).is_some() {
                out.set_tile(index, self.tile(index));
            }
        }
        out
    }
}

/// Whether two tiles are the same one.
fn same(a: Option<&crate::Tile>, b: Option<&crate::Tile>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

impl Mask {
    /// The picture a stroke on the mask changes: what is painted on it, for
    /// a smart mask only its touch-ups.
    pub fn painting(&self) -> Image {
        match (&self.touch, self.smart) {
            (Some(touch), _) => touch.painted.clone(),
            (None, None) => self.image.clone(),
            (None, Some(_)) => Image::new(self.image.size()).unwrap_or_else(|| self.image.clone()),
        }
    }

    /// Has the mask painted with `painting` ([`Self::painting`], changed). An
    /// image of another size is left out.
    pub fn set_painting(&mut self, painting: Image) {
        if painting.size() != self.image.size() {
            return;
        }
        if self.smart.is_none() && self.touch.is_none() {
            self.image = painting;
            return;
        }
        let touch = self.touch.get_or_insert_with(|| Touch {
            made: self.image.clone(),
            painted: Image::new(painting.size()).unwrap_or_else(|| painting.clone()),
        });
        let before = std::mem::replace(&mut touch.painted, painting);
        for index in 0..self.image.tile_count() {
            if !same(before.tile(index), touch.painted.tile(index)) {
                self.image.set_tile(index, touch.tile(index));
            }
        }
    }

    /// Puts in the mask as made from its settings again; its touch-ups stay.
    pub fn set_made(&mut self, made: Image) {
        match &mut self.touch {
            Some(touch) if made.size() == touch.painted.size() => {
                touch.made = made;
                self.image = touch.shown();
            }
            _ => self.image = made,
        }
    }

    /// Takes away what was painted on a smart mask.
    pub fn clear_touch(&mut self) {
        if let Some(touch) = self.touch.take() {
            self.image = touch.made;
            self.strokes.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SmartKind, SmartMask};

    const WHITE: [u8; 4] = [255; 4];
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    fn grey(size: u32, level: u8) -> Image {
        let pixels: Vec<u8> = (0..size * size)
            .flat_map(|_| [level, level, level, 255])
            .collect();
        Image::from_rgba(size, size, size, &pixels).unwrap()
    }

    fn smart() -> Mask {
        let mut mask = Mask::new(128, false).unwrap();
        mask.smart = Some(SmartMask::of(SmartKind::Edges));
        mask.set_made(grey(128, 200));
        mask
    }

    #[test]
    fn touch_ups_stay_when_the_mask_is_made_again() {
        let mut mask = smart();
        assert_eq!(mask.painting().painted_tiles(), 0, "nothing painted yet");
        let mut painting = mask.painting();
        painting.set_pixel(3, 4, BLACK);
        painting.set_pixel(100, 100, WHITE);
        mask.set_painting(painting.clone());
        assert_eq!(mask.image.pixel(3, 4), BLACK);
        assert_eq!(mask.image.pixel(100, 100), WHITE);
        assert_eq!(mask.image.pixel(5, 5), [200, 200, 200, 255]);
        assert_eq!(mask.painting(), painting);

        mask.set_made(grey(128, 40));
        assert_eq!(mask.image.pixel(3, 4), BLACK);
        assert_eq!(mask.image.pixel(100, 100), WHITE);
        assert_eq!(mask.image.pixel(5, 5), [40, 40, 40, 255]);

        // Erased again, the made mask is there as it is now.
        painting.set_pixel(3, 4, [0; 4]);
        mask.set_painting(painting);
        assert_eq!(mask.image.pixel(3, 4), [40, 40, 40, 255]);
        mask.clear_touch();
        assert_eq!((mask.image.clone(), &mask.touch), (grey(128, 40), &None));
    }

    #[test]
    fn half_a_touch_mixes_with_what_was_made() {
        let mut mask = smart();
        let mut painting = mask.painting();
        painting.set_pixel(1, 1, [0, 0, 0, 128]);
        mask.set_painting(painting.clone());
        let [r, _, _, a] = mask.image.pixel(1, 1);
        assert!((98..=101).contains(&r) && a == 255, "{r} {a}");
        // Over nothing at all it is as painted: the mask's own ground shows.
        mask.set_made(Image::new(128).unwrap());
        assert_eq!(mask.image.pixel(1, 1), [0, 0, 0, 128]);
    }

    #[test]
    fn step_by_step_shows_what_all_at_once_does() {
        let mut mask = smart();
        let mut seed = 3u32;
        for _ in 0..200 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut painting = mask.painting();
            let v = (seed >> 8) as u8;
            painting.set_pixel(
                seed >> 25,
                (seed >> 17) & 127,
                [v, v, v, (seed >> 12) as u8],
            );
            mask.set_painting(painting);
            if seed % 17 < 2 {
                mask.set_made(grey(128, v));
            }
            assert_eq!(mask.image, mask.touch.as_ref().unwrap().shown());
        }
    }

    #[test]
    fn a_mask_painted_by_hand_has_no_touch_ups() {
        let mut mask = Mask::new(128, true).unwrap();
        mask.set_painting(grey(128, 9));
        assert_eq!((&mask.image, &mask.touch), (&grey(128, 9), &None));
        // Another size's picture changes nothing.
        mask.set_painting(grey(64, 1));
        assert_eq!(mask.image, grey(128, 9));
    }
}
