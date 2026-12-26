//! The grain chalk and dry brush catch on ([decision 0337](../../../docs/decisions/0337-strokes-follow-the-hand.md)):
//! rough paper that belongs to the shape, not to its texture. It is a noise
//! through the shape's own space, so it looks the same whatever the
//! texture's size, runs on across UV seams, and is the same however often a
//! place is painted: a second pass catches on the same bumps as the first.
//!
//! It is the same on both sides of each of the object's own axes, so mirror
//! painting's two sides match.

use glam::Vec3;

/// How wide the grain is beside the brush's radius, roughly: in steps of
/// two ([`width`]), so that brushes of about the same size share theirs.
const SHARE: f32 = 1.0 / 6.0;

/// The least a grain may be across, in texels: finer, it would only be dust.
const LEAST_TEXELS: f32 = 2.0;

/// How wide the grain is under a brush of `radius` on a shape whose texels
/// are `texel` across, all in the shape's own units: a power of two, so it
/// stays put while the brush's size changes a little.
pub fn width(radius: f32, texel: f32) -> f32 {
    let nearest = (radius * SHARE).max(1e-6).log2().round();
    let least = (texel * LEAST_TEXELS).max(1e-6).log2().ceil();
    let width = nearest.max(least).exp2();
    if width.is_finite() { width } else { 1.0 }
}

/// How high the grain stands at `at`, 0 to 1, where it is `width` across.
pub(crate) fn at(at: Vec3, width: f32) -> f32 {
    let p = at.abs() / width.max(1e-6);
    if !p.is_finite() {
        return 0.5;
    }
    let height = smooth_noise(p) * 0.7 + smooth_noise(p * 2.3 + 17.0) * 0.3;
    // (Smooth noise keeps to the middle: drawn out to use the whole range.)
    ((height - 0.5) * 1.7 + 0.5).clamp(0.0, 1.0)
}

/// The place on a texture that repeats which [`at`] can read without a
/// join at its edges: `u` and `v` in texture widths.
pub(crate) fn on_repeating(u: f32, v: f32) -> Vec3 {
    let fold = |v: f32| {
        let v = v.rem_euclid(1.0);
        v.min(1.0 - v)
    };
    Vec3::new(fold(u), fold(v), 0.0)
}

/// A noise through space, 0 to 1, a random height at each whole place and
/// smooth between them. For places from 0 up.
fn smooth_noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let t = p - cell;
    let t = t * t * (3.0 - 2.0 * t);
    let [x, y, z] = [cell.x as u32, cell.y as u32, cell.z as u32];
    let corner = |dx: u32, dy: u32, dz: u32| {
        crate::tip::hash(
            x.wrapping_add(dx)
                .wrapping_add(z.wrapping_add(dz).wrapping_mul(0x1F1F_7A5B)),
            y.wrapping_add(dy).wrapping_mul(7919),
        )
    };
    let along = |dy: u32, dz: u32| {
        let (a, b) = (corner(0, dy, dz), corner(1, dy, dz));
        a + (b - a) * t.x
    };
    let flat = |dz: u32| {
        let (a, b) = (along(0, dz), along(1, dz));
        a + (b - a) * t.y
    };
    let (a, b) = (flat(0), flat(1));
    a + (b - a) * t.z
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grain_stays_put_and_matches_across_the_axes() {
        for i in 0..200 {
            let i = i as f32;
            let p = Vec3::new(i * 0.37 - 30.0, i * 0.21, 50.0 - i * 0.53);
            let here = at(p, 2.0);
            assert!((0.0..=1.0).contains(&here));
            assert_eq!(here, at(p, 2.0));
            assert_eq!(here, at(p * Vec3::new(-1.0, 1.0, 1.0), 2.0));
            // Close by, it is about as high.
            assert!((here - at(p + Vec3::splat(0.001), 2.0)).abs() < 0.03);
        }
        assert_eq!(at(Vec3::splat(f32::NAN), 2.0), 0.5);
        assert!(at(Vec3::splat(1e30), 1e-30).is_finite());
    }

    #[test]
    fn it_goes_with_the_brush_in_steps_and_never_turns_to_dust() {
        let fine = 0.001;
        assert_eq!(width(24.0, fine), 4.0);
        // A little bigger or smaller: the same paper.
        assert_eq!(width(26.0, fine), 4.0);
        assert_eq!(width(22.0, fine), 4.0);
        assert_eq!(width(48.0, fine), 8.0);
        // Never under two texels.
        assert_eq!(width(1.0, 0.5), 1.0);
        assert!(width(1.0, 3.0) >= 6.0);
        assert!(width(f32::NAN, f32::NAN) > 0.0 && width(0.0, 0.0) > 0.0);
    }

    #[test]
    fn a_repeating_texture_has_no_join() {
        let there = |u: f32, v: f32| at(on_repeating(u, v), 1.0 / 32.0);
        for i in 0..50 {
            let v = i as f32 / 50.0;
            assert!((there(0.0001, v) - there(0.9999, v)).abs() < 0.03, "{v}");
            assert!((there(v, 0.0001) - there(v, 0.9999)).abs() < 0.03, "{v}");
        }
    }
}
