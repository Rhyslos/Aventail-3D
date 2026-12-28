//! A small copy of a texture set, to mix at once while the whole one is
//! being mixed ([decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)):
//! the same layers with the same settings, their pictures a few hundred
//! pixels across. Each small picture is kept, and only the tiles that
//! changed are looked at again, so a dragged setting costs only the mix.

use paint::{ChannelPart, Content, Coverage, Image, Layer, TILE, TextureSet};
use std::collections::HashMap;
use std::sync::Arc;

/// About how many pixels across the small copy is.
const SMALL: u32 = 512;

/// A picture and its small copy.
#[derive(Debug)]
struct Kept {
    of: Image,
    small: Image,
    /// Whether the set last asked for has it.
    used: bool,
}

/// The small copies of one texture set's pictures, by where in the set
/// each is.
#[derive(Debug, Default)]
pub(super) struct SmallCopies {
    kept: HashMap<String, Kept>,
    /// What the shapes cover, and the same as small.
    cover: Option<(Arc<Coverage>, Arc<Coverage>)>,
}

/// How many times smaller the copy of a set `size` pixels across is, or
/// `None` for one small enough already: a power of two, so it divides the
/// tiles evenly.
pub(super) fn times_smaller(size: u32) -> Option<u32> {
    let most = (size / SMALL).min(TILE / 4);
    let times = [16, 8, 4, 2].into_iter().find(|t| *t <= most)?;
    size.is_multiple_of(times).then_some(times)
}

impl SmallCopies {
    /// About how many bytes they take.
    pub(super) fn memory_size(&self) -> usize {
        self.kept.values().map(|k| k.small.memory_size()).sum()
    }

    /// `set` made `times` smaller.
    pub(super) fn of(&mut self, set: &TextureSet, times: u32) -> Option<TextureSet> {
        self.kept.values_mut().for_each(|k| k.used = false);
        let mut out = TextureSet::new(set.size / times)?;
        out.realism = set.realism;
        out.glow_strength = set.glow_strength;
        out.repeats = set.repeats;
        out.layers = self.layers(&set.layers, times, "")?;
        self.kept.retain(|_, k| k.used);
        Some(out)
    }

    fn layers(&mut self, layers: &[Layer], times: u32, within: &str) -> Option<Vec<Layer>> {
        layers
            .iter()
            .enumerate()
            .map(|(i, layer)| {
                let at = format!("{within}/{i}");
                let mut out = Layer {
                    content: match &layer.content {
                        Content::Paint(image) => Content::Paint(self.image(&at, image, times)?),
                        Content::Fill(colour) => Content::Fill(*colour),
                        Content::Change(change) => Content::Change(change.clone()),
                        Content::Group(children) => {
                            Content::Group(self.layers(children, times, &at)?)
                        }
                    },
                    visible: layer.visible,
                    opacity: layer.opacity,
                    blend: layer.blend,
                    clipped: layer.clipped,
                    stencil: layer.stencil,
                    ..Layer::fill("", [0; 4])
                };
                if let Some(mask) = &layer.mask {
                    out.mask = Some(paint::Mask {
                        image: self.image(&format!("{at} mask"), &mask.image, times)?,
                        white: mask.white,
                        inverted: mask.inverted,
                        strokes: Vec::new(),
                        smart: None,
                        touch: None,
                    });
                }
                for channel in paint::Channel::ALL {
                    let part = match layer.channels.get(channel) {
                        Some(ChannelPart::Paint(image)) => {
                            let at = format!("{at} {channel:?}");
                            Some(ChannelPart::Paint(self.image(&at, image, times)?))
                        }
                        Some(ChannelPart::Fill(value)) => Some(ChannelPart::Fill(*value)),
                        None => None,
                    };
                    *out.channels.get_mut(channel) = part;
                }
                Some(out)
            })
            .collect()
    }

    /// `cover` made `times` smaller, once.
    pub(super) fn cover(
        &mut self,
        cover: Option<&Arc<Coverage>>,
        times: u32,
    ) -> Option<Arc<Coverage>> {
        let cover = cover?;
        let size = cover.size() / times;
        if let Some((of, small)) = &self.cover
            && Arc::ptr_eq(of, cover)
            && small.size() == size
        {
            return Some(Arc::clone(small));
        }
        let small = Arc::new(cover.smaller(times));
        self.cover = Some((Arc::clone(cover), Arc::clone(&small)));
        Some(small)
    }

    /// `image` made `times` smaller, only the parts that changed since the
    /// picture last asked for at the same place.
    pub(super) fn image(&mut self, at: &str, image: &Image, times: u32) -> Option<Image> {
        let size = image.size() / times;
        let blank = || {
            Some(Kept {
                of: Image::new(image.size())?,
                small: Image::new(size)?,
                used: true,
            })
        };
        let fits = |k: &Kept| k.of.size() == image.size() && k.small.size() == size;
        if !self.kept.get(at).is_some_and(fits) {
            self.kept.insert(at.to_string(), blank()?);
        }
        let kept = self.kept.get_mut(at)?;
        kept.used = true;
        for index in 0..image.tile_count() {
            if !super::same_tile(kept.of.tile(index), image.tile(index)) {
                shrink(image, index, times, &mut kept.small);
            }
        }
        kept.of = image.clone();
        Some(kept.small.clone())
    }
}

/// Puts tile `index` of `image`, made `times` smaller, into `small`: each
/// pixel the average of four of those it stands for, spread over them,
/// weighted by their coverage.
fn shrink(image: &Image, index: usize, times: u32, small: &mut Image) {
    let (x0, y0, width, height) = image.tile_area(index);
    let tile = image.tile(index);
    let read = |x: u32, y: u32| {
        let at = ((y * TILE + x) * 4) as usize;
        tile.map_or([0; 4], |t| [t[at], t[at + 1], t[at + 2], t[at + 3]])
    };
    // The small picture's tile this one lies in, changed as a whole.
    let across = small.tiles_across();
    let (left, top) = (x0 / times, y0 / times);
    let place = ((top / TILE) * across + left / TILE) as usize;
    let mut pixels = small
        .tile(place)
        .map_or_else(|| vec![0; paint::TILE_BYTES], |t| t.to_vec());
    let (near, far) = (times / 4, times - 1 - times / 4);
    for y in (0..height).step_by(times as usize) {
        for x in (0..width).step_by(times as usize) {
            let mut sum = [0u32; 4];
            for (dx, dy) in [(near, near), (far, near), (near, far), (far, far)] {
                let pixel = read(x + dx, y + dy);
                let alpha = u32::from(pixel[3]);
                for c in 0..3 {
                    sum[c] += u32::from(pixel[c]) * alpha;
                }
                sum[3] += alpha;
            }
            let pixel = match sum[3] {
                0 => [0; 4],
                a => [
                    (sum[0] / a) as u8,
                    (sum[1] / a) as u8,
                    (sum[2] / a) as u8,
                    (a / 4) as u8,
                ],
            };
            let (x, y) = ((left + x / times) % TILE, (top + y / times) % TILE);
            let at = ((y * TILE + x) * 4) as usize;
            pixels[at..at + 4].copy_from_slice(&pixel);
        }
    }
    let empty = pixels.iter().all(|b| *b == 0);
    small.set_tile(place, (!empty).then(|| Arc::new(pixels)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_big_textures_have_a_smaller_copy() {
        for (size, times) in [
            (64, None),
            (512, None),
            (1023, None),
            (1024, Some(2)),
            (2048, Some(4)),
            (3000, Some(4)),
            (4096, Some(8)),
            (16384, Some(16)),
        ] {
            assert_eq!(times_smaller(size), times, "{size}");
        }
    }

    #[test]
    fn a_small_copy_looks_like_the_set_and_follows_it() {
        let mut image = Image::new(1024).unwrap();
        for y in 0..1024 {
            for x in 0..512 {
                image.set_pixel(x, y, [200, 100, 50, 255]);
            }
        }
        let mut set = TextureSet::new(1024).unwrap();
        let mut layer = Layer::paint("Paint", image);
        layer.opacity = 0.5;
        layer.channels.metal = Some(ChannelPart::Fill([255; 4]));
        set.layers.push(Layer::group("Group", vec![layer]));
        let mut copies = SmallCopies::default();
        let small = copies.of(&set, 2).unwrap();
        assert_eq!(small.size, 512);
        let inside = |set: &TextureSet| set.layers[0].children().unwrap()[0].clone();
        let layer = inside(&small);
        assert_eq!(layer.opacity, 0.5);
        assert_eq!(layer.channels.metal, Some(ChannelPart::Fill([255; 4])));
        assert_eq!(layer.image().unwrap().pixel(100, 300), [200, 100, 50, 255]);
        assert_eq!(layer.image().unwrap().pixel(255, 511), [200, 100, 50, 255]);
        assert_eq!(layer.image().unwrap().pixel(256, 0), [0; 4]);
        assert!(copies.memory_size() > 0);
        // A stroke in one corner: only its tile is another.
        let mut again = set.clone();
        if let Content::Group(children) = &mut again.layers[0].content
            && let Some(image) = children[0].image_mut()
        {
            for y in 1000..1024 {
                for x in 1000..1024 {
                    image.set_pixel(x, y, [9, 9, 9, 255]);
                }
            }
        }
        let after = inside(&copies.of(&again, 2).unwrap());
        let (was, now) = (layer.image().unwrap(), after.image().unwrap());
        assert_eq!(now.pixel(511, 511), [9, 9, 9, 255]);
        let others = (0..was.tile_count())
            .filter(|i| !super::super::same_tile(was.tile(*i), now.tile(*i)))
            .count();
        assert_eq!(others, 1);
        // Layers gone leave nothing behind.
        copies.of(&TextureSet::new(1024).unwrap(), 2).unwrap();
        assert_eq!(copies.memory_size(), 0);
    }
}
