//! Reading paint between texels ([decision 0335](../../../docs/decisions/0335-paint-is-never-lost.md)):
//! for paint moved with its polygons and textures made another size.
//!
//! Only texels the UV pieces cover are read: the empty ones round a piece
//! would make its paint a little more see-through at the edges each time
//! it moves, until the seams open.

use crate::coverage::Coverage;
use crate::image::Image;
use glam::Vec2;

/// A place on a texture that may repeat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    /// In texels, their middles at whole numbers.
    pub(crate) at: Vec2,
    /// The first texel (column and row) and the last one that may be read:
    /// the whole squares its triangle lies in. Past them the texture is
    /// another's.
    pub(crate) from: (i64, i64),
    pub(crate) to: (i64, i64),
}

impl Place {
    /// `at` on a texture `size` texels across that doesn't repeat.
    pub(crate) fn inside(at: Vec2, size: u32) -> Self {
        let last = i64::from(size) - 1;
        Self {
            at,
            from: (0, 0),
            to: (last, last),
        }
    }

    /// The place `weights` of a triangle with its corners at `uvs`, on a
    /// texture `size` texels across.
    pub(crate) fn on(uvs: &[Vec2; 3], weights: [f32; 3], size: f32) -> Self {
        let [a, b, c] = uvs;
        let uv = *a * weights[0] + *b * weights[1] + *c * weights[2];
        let (lo, hi) = (a.min(*b).min(*c), a.max(*b).max(*c));
        // The texture's squares, rows running down from the top. (UVs a
        // million squares off are a mistake: anywhere will do.)
        let side = size as i64;
        let cell = |v: f32| v.clamp(-1e6, 1e6) as i64;
        let first = |lo: f32| cell((lo + 1e-5).floor());
        let last = |lo: f32, hi: f32| cell((hi - 1e-5).ceil()).max(first(lo) + 1);
        Self {
            at: Vec2::new(uv.x * size - 0.5, (1.0 - uv.y) * size - 0.5),
            from: (first(lo.x) * side, (1 - last(lo.y, hi.y)) * side),
            to: (last(lo.x, hi.x) * side - 1, (1 - first(lo.y)) * side - 1),
        }
    }
}

/// `image` at `place`, mixed from the four texels around it by their
/// paint, so empty texels don't darken the edge of paint. Of the four,
/// those `cover` leaves out don't count, unless it leaves out them all.
pub(crate) fn sample(image: &Image, place: &Place, cover: Option<&Coverage>) -> [u8; 4] {
    let size = i64::from(image.size());
    let low = Vec2::new(place.from.0 as f32, place.from.1 as f32);
    let high = Vec2::new(place.to.0 as f32, place.to.1 as f32);
    if !place.at.is_finite() || size == 0 {
        return [0; 4];
    }
    let at = place.at.clamp(low, high.max(low));
    let (fx, fy) = (at.x - at.x.floor(), at.y - at.y.floor());
    let (x0, y0) = (at.x.floor() as i64, at.y.floor() as i64);
    let (x1, y1) = ((x0 + 1).min(place.to.0), (y0 + 1).min(place.to.1));
    let four = [
        (x0, y0, (1.0 - fx) * (1.0 - fy)),
        (x1, y0, fx * (1.0 - fy)),
        (x0, y1, (1.0 - fx) * fy),
        (x1, y1, fx * fy),
    ];
    let counts = |x: i64, y: i64| cover.is_none_or(|c| c.at(x, y));
    let covered: f32 = four
        .iter()
        .filter(|(x, y, _)| counts(*x, *y))
        .map(|(.., k)| k)
        .sum();
    // (Hardly any of it covered: as if there were no pieces.)
    let all = covered < 0.05;
    let whole = if all { 1.0 } else { covered };
    let mut sum = [0.0f32; 4];
    for (x, y, k) in four {
        if !all && !counts(x, y) {
            continue;
        }
        let p = image.pixel(x.rem_euclid(size) as u32, y.rem_euclid(size) as u32);
        let a = p[3] as f32 / 255.0 * k / whole;
        for c in 0..3 {
            sum[c] += p[c] as f32 * a;
        }
        sum[3] += a;
    }
    if sum[3] <= 1e-6 {
        return [0; 4];
    }
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [
        byte(sum[0] / sum[3]),
        byte(sum[1] / sum[3]),
        byte(sum[2] / sum[3]),
        byte(sum[3] * 255.0),
    ]
}

/// The average of `colours`, weighted by their paint.
pub(crate) fn average(colours: impl Iterator<Item = [u8; 4]>) -> [u8; 4] {
    let mut sum = [0.0f32; 4];
    let mut count = 0.0f32;
    for c in colours {
        let a = c[3] as f32 / 255.0;
        for k in 0..3 {
            sum[k] += c[k] as f32 * a;
        }
        sum[3] += a;
        count += 1.0;
    }
    if sum[3] <= 1e-6 || count <= 0.0 {
        return [0; 4];
    }
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    [
        byte(sum[0] / sum[3]),
        byte(sum[1] / sum[3]),
        byte(sum[2] / sum[3]),
        byte(sum[3] / count * 255.0),
    ]
}

/// What `shapes`' pieces cover of a texture `size` texels across.
pub(crate) fn covered_by(shapes: &[crate::follow::Shape<'_>], size: u32) -> Option<Coverage> {
    let mut cover = Coverage::new(size);
    let mut any = false;
    for shape in shapes {
        for t in shape.surface.triangles() {
            if shape.slots.contains(&t.slot) {
                cover.add(t.uvs);
                any = true;
            }
        }
    }
    any.then_some(cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_stay_in_the_squares_their_triangle_lies_in() {
        let uvs = |x: f32, y: f32| {
            [Vec2::ZERO, Vec2::X * 0.5, Vec2::Y * 0.5].map(|p| p + Vec2::new(x, y))
        };
        let place = |x, y| Place::on(&uvs(x, y), [1.0, 0.0, 0.0], 64.0);
        // Inside the square, its texels; its corner at U 0, V 0 is the
        // bottom left.
        let p = place(0.0, 0.0);
        assert_eq!((p.from, p.to), ((0, 0), (63, 63)));
        assert_eq!(p.at, Vec2::new(-0.5, 63.5));
        // One square right and two down; and across an edge.
        let p = place(1.0, -2.0);
        assert_eq!((p.from, p.to), ((64, 128), (127, 191)));
        let p = place(0.75, 0.75);
        assert_eq!((p.from, p.to), ((0, -64), (127, 63)));
        // Absurd ones do no harm.
        let image = Image::new(64).unwrap();
        for far in [1e30, -1e30, f32::NAN, f32::INFINITY] {
            assert_eq!(sample(&image, &place(far, far), None), [0; 4]);
        }
    }

    #[test]
    fn the_empty_texels_round_a_piece_dont_count() {
        // Columns 0 to 31 belong to a piece, painted; the rest is empty.
        let mut image = Image::new(64).unwrap();
        let mut cover = Coverage::new(64);
        cover.add([Vec2::ZERO, Vec2::new(0.495, 0.0), Vec2::new(0.495, 1.0)]);
        cover.add([Vec2::ZERO, Vec2::new(0.495, 1.0), Vec2::Y]);
        for y in 0..64 {
            for x in 0..32 {
                image.set_pixel(x, y, [200, 10, 10, 255]);
            }
        }
        assert!(cover.at(31, 9) && !cover.at(32, 9));
        let edge = Place::inside(Vec2::new(31.4, 9.0), 64);
        assert_eq!(sample(&image, &edge, None)[3], 153);
        assert_eq!(sample(&image, &edge, Some(&cover)), [200, 10, 10, 255]);
        // What is see-through on the piece itself stays so.
        image.set_pixel(31, 9, [0; 4]);
        assert_eq!(sample(&image, &edge, Some(&cover))[3], 0);
    }
}
