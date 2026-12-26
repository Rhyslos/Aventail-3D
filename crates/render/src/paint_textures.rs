//! Painted textures on the GPU ([decision 0177](../../../docs/decisions/0177-texture-painter-plan.md)):
//! one texture per texture set, with every smaller copy for far away, and
//! a bind group per texture so each material slot of a painted surface
//! can be drawn with its own.
//!
//! A texture keeps a copy of its pixels (and its smaller copies) in the
//! computer's memory, so a brush stroke uploads only the area it changed
//! and the smaller copies of just that area.
//!
//! What it is given is the finished picture, nothing in it see-through: the
//! paint laid over the material's own colour
//! ([decision 0334](../../../docs/decisions/0334-paint-has-one-colour-everywhere.md)).
//! The alpha says how much each pixel counts: a smaller copy's pixel is
//! the average of those a UV piece covers, and one no piece covers takes
//! the colours beside it, so nothing round a piece ever shows on it (for an
//! alpha card, the alpha is how solid it is, which comes to the same).

use std::collections::HashMap;

/// Which of a texture set's maps a texture is (decision 0207): its
/// colour, its surface (roughness in red, metal in green, height in
/// blue, linear), or its glow (sRGB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PaintMap {
    /// The mixed colour.
    Colour,
    /// Roughness (red) and metal (green), linear values.
    Surface,
    /// The light it gives off.
    Glow,
}

impl PaintMap {
    /// Whether its values are linear rather than sRGB colours.
    fn linear(self) -> bool {
        self == PaintMap::Surface
    }
}

/// One painted texture.
struct PaintTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: u32,
    /// Each level's pixels (RGBA), the full size first.
    levels: Vec<Vec<u8>>,
    /// How many of the largest levels the graphics card can't take (a
    /// texture bigger than its largest image, decision 0191): the card
    /// gets the levels from this one down.
    skip: u32,
}

/// Every painted texture by key and map, see-through stand-ins for slots
/// and maps without one, and a bind group per colour key holding its
/// colour, surface and glow.
pub(crate) struct PaintTextures {
    maps: HashMap<(u64, PaintMap), PaintTexture>,
    blank: PaintTexture,
    blank_linear: PaintTexture,
    /// Each colour key's bind group with the placements buffer, once
    /// made.
    groups: HashMap<u64, wgpu::BindGroup>,
    blank_group: Option<wgpu::BindGroup>,
}

impl std::fmt::Debug for PaintTextures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaintTextures")
            .field("textures", &self.maps.len())
            .finish()
    }
}

impl PaintTextures {
    pub(crate) fn new(device: &wgpu::Device, queue: Option<&wgpu::Queue>) -> Self {
        Self {
            maps: HashMap::new(),
            blank: PaintTexture::new(device, queue, 1, &[0; 4], false),
            blank_linear: PaintTexture::new(device, queue, 1, &[0; 4], true),
            groups: HashMap::new(),
            blank_group: None,
        }
    }

    /// Sets map `map` of texture `key` to `rgba` (`size` square), made
    /// new. Its bind group is made again when the placements buffer is
    /// known.
    pub(crate) fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: u64,
        map: PaintMap,
        size: u32,
        rgba: &[u8],
    ) {
        if size == 0 || rgba.len() != (size as usize).pow(2) * 4 {
            return;
        }
        let texture = PaintTexture::new(device, Some(queue), size, rgba, map.linear());
        self.maps.insert((key, map), texture);
        self.groups.remove(&key);
    }

    /// Replaces the area of map `map` of texture `key` from column `x`,
    /// row `y`, `width` × `height` pixels, with `rgba`, and its smaller
    /// copies.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn update(
        &mut self,
        queue: &wgpu::Queue,
        key: u64,
        map: PaintMap,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if let Some(texture) = self.maps.get_mut(&(key, map)) {
            texture.update(queue, x, y, width, height, rgba);
        }
    }

    /// Forgets map `map` of texture `key` (every map, for the colour).
    pub(crate) fn remove(&mut self, key: u64, map: PaintMap) {
        if map == PaintMap::Colour {
            self.maps.retain(|(k, _), _| *k != key);
        } else {
            self.maps.remove(&(key, map));
        }
        self.groups.remove(&key);
    }

    /// The memory the painted textures take: on the graphics card, and
    /// their copies (with every smaller copy) here, in bytes.
    pub(crate) fn memory(&self) -> crate::HeldMemory {
        let mut held = crate::HeldMemory::default();
        for texture in self.maps.values() {
            let here: u64 = texture.levels.iter().map(|l| l.len() as u64).sum();
            let skipped: u64 = texture
                .levels
                .iter()
                .take(texture.skip as usize)
                .map(|l| l.len() as u64)
                .sum();
            held.cpu += here;
            held.gpu += here - skipped;
        }
        held
    }

    /// The keys holding map `map`.
    pub(crate) fn keys(&self, map: PaintMap) -> Vec<u64> {
        self.maps
            .keys()
            .filter(|(_, m)| *m == map)
            .map(|(k, _)| *k)
            .collect()
    }

    /// Whether texture `key` holds map `map`.
    pub(crate) fn has(&self, key: u64, map: PaintMap) -> bool {
        self.maps.contains_key(&(key, map))
    }

    /// Makes the bind groups that are missing (or all of them, with
    /// `again`, after the placements buffer was replaced) from each
    /// key's colour, surface and glow views.
    pub(crate) fn bind<'a>(
        &'a mut self,
        again: bool,
        make: impl Fn([&wgpu::TextureView; 3]) -> wgpu::BindGroup,
    ) {
        if again {
            self.groups.clear();
            self.blank_group = None;
        }
        if self.blank_group.is_none() {
            self.blank_group = Some(make([
                &self.blank.view,
                &self.blank_linear.view,
                &self.blank.view,
            ]));
        }
        for key in self.keys(PaintMap::Colour) {
            if self.groups.contains_key(&key) {
                continue;
            }
            let maps = &self.maps;
            let view = |map: PaintMap, blank: &'a PaintTexture| -> &'a wgpu::TextureView {
                maps.get(&(key, map)).map_or(&blank.view, |t| &t.view)
            };
            let group = make([
                view(PaintMap::Colour, &self.blank),
                view(PaintMap::Surface, &self.blank_linear),
                view(PaintMap::Glow, &self.blank),
            ]);
            self.groups.insert(key, group);
        }
    }

    /// The bind group to draw a slot painted with texture `key` (0, or
    /// one not uploaded: the see-through stand-in).
    pub(crate) fn group(&self, key: u64) -> Option<&wgpu::BindGroup> {
        self.groups
            .get(&key)
            .filter(|_| key != 0)
            .or(self.blank_group.as_ref())
    }
}

impl PaintTexture {
    fn new(
        device: &wgpu::Device,
        queue: Option<&wgpu::Queue>,
        size: u32,
        rgba: &[u8],
        linear: bool,
    ) -> Self {
        let count = 32 - size.leading_zeros();
        let skip = levels_to_skip(size, device.limits().max_texture_dimension_2d);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("painted texture"),
            size: wgpu::Extent3d {
                width: (size >> skip).max(1),
                height: (size >> skip).max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: count - skip,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if linear {
                wgpu::TextureFormat::Rgba8Unorm
            } else {
                wgpu::TextureFormat::Rgba8UnormSrgb
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut levels = vec![rgba.to_vec()];
        let mut side = size;
        while side > 1 {
            let next = halved(levels.last().map_or(&[][..], Vec::as_slice), side);
            side = (side / 2).max(1);
            levels.push(next);
        }
        let out = Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            texture,
            size,
            levels,
            skip,
        };
        if let Some(queue) = queue {
            for level in 0..out.levels.len() as u32 {
                let side = out.side(level);
                out.write(queue, level, 0, 0, side, side);
            }
        }
        out
    }

    /// Pixels across level `level`.
    fn side(&self, level: u32) -> u32 {
        (self.size >> level).max(1)
    }

    /// Writes the area of level `level` from its copy here to the GPU
    /// (nothing for a level the card doesn't hold).
    fn write(&self, queue: &wgpu::Queue, level: u32, x: u32, y: u32, width: u32, height: u32) {
        if level < self.skip {
            return;
        }
        let side = self.side(level);
        let pixels = &self.levels[level as usize];
        let start = ((y * side + x) * 4) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: level - self.skip,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &pixels[start..],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side * 4),
                rows_per_image: Some(side),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    fn update(
        &mut self,
        queue: &wgpu::Queue,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) {
        if width == 0
            || height == 0
            || x.saturating_add(width) > self.size
            || y.saturating_add(height) > self.size
            || rgba.len() != (width * height * 4) as usize
        {
            return;
        }
        let size = self.size as usize;
        for row in 0..height as usize {
            let to = ((y as usize + row) * size + x as usize) * 4;
            let from = row * width as usize * 4;
            self.levels[0][to..to + width as usize * 4]
                .copy_from_slice(&rgba[from..from + width as usize * 4]);
        }
        self.write(queue, 0, x, y, width, height);
        // The smaller copies of just that area.
        let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + width, y + height);
        for level in 1..self.levels.len() {
            let (from_side, side) = (self.side(level as u32 - 1), self.side(level as u32));
            (x0, y0) = (x0 / 2, y0 / 2);
            (x1, y1) = (x1.div_ceil(2).min(side), y1.div_ceil(2).min(side));
            let (before, rest) = self.levels.split_at_mut(level);
            let (source, target) = (&before[level - 1], &mut rest[0]);
            for [x0, y0, x1, y1] in halve_area(source, from_side, target, [x0, y0, x1, y1]) {
                self.write(queue, level as u32, x0, y0, x1 - x0, y1 - y0);
            }
        }
    }
}

/// How many of the largest levels of a texture `size` pixels across to
/// leave off a graphics card whose largest image is `most` pixels across.
fn levels_to_skip(size: u32, most: u32) -> u32 {
    let count = 32 - size.leading_zeros();
    let mut skip = 0;
    while (size >> skip) > most.max(1) && skip + 1 < count {
        skip += 1;
    }
    skip
}

/// Each 2 × 2 block of an image `side` pixels square made into one pixel,
/// as the GPU sizes smaller copies (half, rounded down; an odd last row or
/// column folded into the block before it is left out).
fn halved(rgba: &[u8], side: u32) -> Vec<u8> {
    let half = (side / 2).max(1);
    let mut out = vec![0u8; (half * half * 4) as usize];
    let all = [0, 0, half, half];
    halve(rgba, side, &mut out, all);
    spread(&mut out, half, all);
    out
}

/// Works out the pixels of `target` from `x0`, `y0` up to `x1`, `y1`, half
/// the size of `source` (`side` pixels across): each the average of the
/// four it stands for, by how much each counts (its alpha), or of all four
/// alike where none does.
fn halve(source: &[u8], side: u32, target: &mut [u8], [x0, y0, x1, y1]: [u32; 4]) {
    let half = (side / 2).max(1);
    if side == 1 {
        return target.copy_from_slice(source);
    }
    let (from, to) = (side as usize * 4, half as usize * 4);
    let (left, right) = (x0 as usize, x1 as usize);
    for y in y0 as usize..y1 as usize {
        let row = |y: usize| source.get(y * from + left * 8..y * from + right * 8);
        let (Some(above), Some(below)) = (row(y * 2), row(y * 2 + 1)) else {
            return;
        };
        let Some(out) = target.get_mut(y * to + left * 4..y * to + right * 4) else {
            return;
        };
        for ((out, a), b) in out
            .chunks_exact_mut(4)
            .zip(above.chunks_exact(8))
            .zip(below.chunks_exact(8))
        {
            out.copy_from_slice(&together([
                [a[0], a[1], a[2], a[3]],
                [a[4], a[5], a[6], a[7]],
                [b[0], b[1], b[2], b[3]],
                [b[4], b[5], b[6], b[7]],
            ]));
        }
    }
}

/// Four pixels made into one.
#[inline]
fn together(four: [[u8; 4]; 4]) -> [u8; 4] {
    let alpha: u32 = four.iter().map(|p| u32::from(p[3])).sum();
    let mut out = [0; 4];
    if alpha == 0 || alpha == 4 * 255 {
        for (c, out) in out.iter_mut().take(3).enumerate() {
            let sum: u32 = four.iter().map(|p| u32::from(p[c])).sum();
            *out = ((sum + 2) / 4) as u8;
        }
    } else {
        for (c, out) in out.iter_mut().take(3).enumerate() {
            let sum: u32 = four.iter().map(|p| u32::from(p[c]) * u32::from(p[3])).sum();
            *out = ((sum + alpha / 2) / alpha) as u8;
        }
    }
    // Rounded up: a pixel counts however little of it is covered.
    out[3] = alpha.div_ceil(4) as u8;
    out
}

/// Gives each pixel of a smaller copy (`side` across) between `x0`, `y0`
/// and `x1`, `y1` that nothing covers the average of the covered ones
/// beside it, the copy going on past its edges from the other side.
fn spread(level: &mut [u8], side: u32, [x0, y0, x1, y1]: [u32; 4]) {
    for y in y0..y1 {
        for x in x0..x1 {
            let at = ((y * side + x) * 4) as usize;
            if level[at + 3] != 0 {
                continue;
            }
            let (mut sum, mut n) = ([0u32; 3], 0);
            for dy in [side - 1, 0, 1] {
                for dx in [side - 1, 0, 1] {
                    let from = (((y + dy) % side * side + (x + dx) % side) * 4) as usize;
                    if level[from + 3] != 0 {
                        for (sum, value) in sum.iter_mut().zip(&level[from..from + 3]) {
                            *sum += u32::from(*value);
                        }
                        n += 1;
                    }
                }
            }
            for (to, sum) in level[at..at + 3].iter_mut().zip(sum) {
                *to = u32::checked_div(sum, n).map_or(*to, |v| v as u8);
            }
        }
    }
}

/// Works out an area of a smaller copy ([`halve`]) and the pixels just
/// round it, whose colours may come from it ([`spread`]), and gives the
/// areas to write: more than one where it lies at an edge, since the copy
/// goes on from its other side.
fn halve_area(
    source: &[u8],
    side: u32,
    target: &mut [u8],
    [x0, y0, x1, y1]: [u32; 4],
) -> Vec<[u32; 4]> {
    let half = (side / 2).max(1);
    let spans = |from: u32, to: u32| -> Vec<(u32, u32)> {
        let mut out = vec![(from.saturating_sub(1), (to + 1).min(half))];
        if from == 0 && to + 1 < half {
            out.push((half - 1, half));
        }
        if to == half && from > 1 {
            out.push((0, 1));
        }
        out
    };
    let mut areas = Vec::new();
    for (y0, y1) in spans(y0, y1) {
        for (x0, x1) in spans(x0, x1) {
            areas.push([x0, y0, x1, y1]);
        }
    }
    for area in &areas {
        halve(source, side, target, *area);
    }
    for area in &areas {
        spread(target, half, *area);
    }
    areas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textures_too_big_for_the_card_leave_off_their_largest_levels() {
        assert_eq!(levels_to_skip(4096, 8192), 0);
        assert_eq!(levels_to_skip(4096, 4096), 0);
        assert_eq!(levels_to_skip(8192, 4096), 1);
        assert_eq!(levels_to_skip(16384, 2048), 3);
        // Never every level, however small the card says it is.
        assert_eq!(levels_to_skip(4, 0), 2);
        assert_eq!(levels_to_skip(1, 0), 0);
    }

    #[test]
    fn halving_averages_blocks_by_how_much_each_pixel_counts() {
        // One covered pixel in four: its colour, not a quarter of it.
        let rgba = [200, 100, 0, 255, 9, 9, 9, 0, 9, 9, 9, 0, 9, 9, 9, 0];
        assert_eq!(halved(&rgba, 2), vec![200, 100, 0, 64]);
        // Two that count alike, and one that counts little.
        let rgba = [100, 0, 0, 255, 200, 0, 0, 255, 255, 0, 0, 1, 0, 0, 0, 0];
        assert_eq!(halved(&rgba, 2), vec![150, 0, 0, 128]);
        // Nothing covered: all alike.
        let rgba = [10, 0, 0, 0, 20, 0, 0, 0, 30, 0, 0, 0, 40, 0, 0, 0];
        assert_eq!(halved(&rgba, 2), vec![25, 0, 0, 0]);
        // An odd size leaves its last row and column out.
        let three = [30, 40, 50, 255].repeat(9);
        assert_eq!(halved(&three, 3), vec![30, 40, 50, 255]);
    }

    #[test]
    fn colours_dont_darken_from_copy_to_copy() {
        // Rounded down each time, a light noise lost some levels on the way
        // to its smallest copies.
        let mut level: Vec<u8> = (0..256 * 256)
            .flat_map(|i: u32| {
                let v = 200 + (i.wrapping_mul(2_654_435_761) >> 30) as u8;
                [v, v, v, 255]
            })
            .collect();
        let mut side = 256;
        while side > 1 {
            level = halved(&level, side);
            side /= 2;
        }
        assert!((201..=202).contains(&level[0]), "{level:?}");
    }

    #[test]
    fn pixels_no_piece_covers_take_the_colours_beside_them() {
        // One covered block in the corner of 8 × 8: in the copy of 4 × 4
        // the pixels round it, across the edges too, are its colour.
        let mut rgba = [0u8, 0, 0, 0].repeat(64);
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let at = (y * 8 + x) * 4;
            rgba[at..at + 4].copy_from_slice(&[250, 120, 60, 255]);
        }
        let small = halved(&rgba, 8);
        let at = |x: usize, y: usize| &small[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        assert_eq!(at(0, 0), [250, 120, 60, 255]);
        for (x, y) in [(1, 0), (1, 1), (3, 0), (0, 3), (3, 3)] {
            assert_eq!(at(x, y), [250, 120, 60, 0], "{x} {y}");
        }
        assert_eq!(at(2, 2), [0; 4]);
    }

    #[test]
    fn a_changed_area_is_made_smaller_as_the_whole_would_be() {
        let side = 32u32;
        let mut seed = 9u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let mut rgba: Vec<u8> = (0..side * side)
            .flat_map(|_| [next(), next(), next(), if next() > 200 { 255 } else { 0 }])
            .collect();
        let mut small = halved(&rgba, side);
        for area in [
            [0, 0, 6, 4],
            [26, 28, 32, 32],
            [10, 0, 14, 32],
            [7, 9, 8, 10],
        ] {
            let [x0, y0, x1, y1] = area;
            for y in y0..y1 {
                for x in x0..x1 {
                    let at = ((y * side + x) * 4) as usize;
                    rgba[at..at + 4].copy_from_slice(&[next(), 7, next(), (x % 2 * 255) as u8]);
                }
            }
            let before = small.clone();
            let halves = [x0 / 2, y0 / 2, x1.div_ceil(2), y1.div_ceil(2)];
            let areas = halve_area(&rgba, side, &mut small, halves);
            assert_eq!(small, halved(&rgba, side), "{area:?}");
            // Everything that changed is written.
            for (i, (a, b)) in before.chunks(4).zip(small.chunks(4)).enumerate() {
                let (x, y) = (i as u32 % 16, i as u32 / 16);
                let inside = |a: &[u32; 4]| x >= a[0] && y >= a[1] && x < a[2] && y < a[3];
                assert!(a == b || areas.iter().any(inside), "{x} {y} of {area:?}");
            }
        }
    }
}
