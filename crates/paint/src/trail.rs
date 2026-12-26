//! Where a stroke's dabs go on the model
//! ([decision 0333](../../../docs/decisions/0333-even-strokes.md)): spaced
//! along the surface, not across the screen, so a stroke is as smooth on a
//! side turned far away as straight on.
//!
//! The mouse's way across the screen is followed on the surface in steps
//! small enough that the straight line between two is as good as the way
//! along it. Where the surface under the mouse jumps (from a nose to the
//! cheek behind it, over the gap between two parts) the jump doesn't
//! count: the stroke goes on where it lands.

use glam::{Vec2, Vec3};

/// A place on the surface under a spot of the screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// The spot, in screen points.
    pub screen: Vec2,
    /// How far along the mouse's move it is, 0 to 1.
    pub along: f32,
    /// The place, in the world.
    pub world: Vec3,
    /// Which triangle of the surface it is on.
    pub triangle: usize,
    /// How far apart dabs are here, in the units the stroke is measured
    /// in (world units, or texels).
    pub gap: f32,
    /// Which way the stroke goes there, in the world (unit length); zero
    /// before it has moved. Set by [`Trail::go`].
    pub way: Vec3,
}

/// How far a stroke has gone since its last dab.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Trail {
    /// Since the last dab, as a share of the gap between two; none before
    /// the first.
    gone: Option<f32>,
    /// Which way it went last.
    way: Vec3,
}

/// The mouse's way is looked at at least this often, in screen points, so
/// a thin part isn't jumped over.
const LOOK: f32 = 4.0;

/// Two spots closer than this on screen whose places still lie farther
/// apart than [`JUMP`] gaps are on different parts of the surface.
const CLOSEST: f32 = 1.0 / 64.0;

/// See [`CLOSEST`].
const JUMP: f32 = 1.0;

/// Spots are looked at closer until this share of a gap at most lies
/// between two, so the way between them is as good as straight.
const FINE: f32 = 0.5;

/// Where the surface under the mouse ends, it is looked for this closely,
/// in screen points.
const END: f32 = 0.5;

/// The most dabs one move of the mouse makes: more than any stroke on
/// screen needs, so only broken numbers meet it.
const MOST: usize = 20_000;

impl Trail {
    /// The dabs of a move of the mouse from `from` to `to`, in screen
    /// points. `find` gives the place under a spot of the screen (how far
    /// along the move it is also given), and `apart` how far apart two
    /// close places are, in the units of [`Spot::gap`].
    pub fn go(
        &mut self,
        (from, to): (Vec2, Vec2),
        find: &mut dyn FnMut(Vec2, f32) -> Option<Spot>,
        apart: &dyn Fn(&Spot, &Spot) -> f32,
    ) -> Vec<Spot> {
        let mut out = Vec::new();
        let length = from.distance(to);
        if !length.is_finite() {
            return out;
        }
        let mut look = |t: f32| (t, find(from.lerp(to, t), t));
        let mut last = look(0.0);
        if self.gone.is_none()
            && let Some(first) = last.1
        {
            // A stroke's start: a dab at once.
            self.gone = Some(0.0);
            out.push(Spot {
                way: self.way,
                ..first
            });
        }
        let started = !out.is_empty();
        let parts = (length / LOOK).ceil().clamp(1.0, 4096.0) as u32;
        if length <= 0.0 {
            return out;
        }
        // What is still to be gone over, the nearest last.
        let mut ahead: Vec<(f32, Option<Spot>)> = Vec::new();
        for n in 1..=parts {
            ahead.push(look(n as f32 / parts as f32));
            while let Some(&next) = ahead.last() {
                let screen = (next.0 - last.0) * length;
                let split = match (&last.1, &next.1) {
                    (Some(a), Some(b)) => steps(a, b, apart) > FINE && screen > CLOSEST,
                    (None, None) => false,
                    _ => screen > END,
                };
                if split {
                    ahead.push(look((last.0 + next.0) * 0.5));
                    continue;
                }
                ahead.pop();
                match (&last.1, &next.1) {
                    (Some(a), Some(b)) if steps(a, b, apart) <= JUMP => {
                        self.walk((last.0, a), (next.0, b), apart, &mut look, &mut out);
                    }
                    (_, Some(b)) => {
                        // Onto another part, or onto the shape again: a dab
                        // at once, as at a stroke's start.
                        self.gone = Some(0.0);
                        out.push(Spot {
                            way: self.way,
                            ..*b
                        });
                    }
                    (_, None) => {}
                }
                last = next;
                if out.len() >= MOST {
                    return out;
                }
            }
        }
        // The stroke's first dab lies the way the stroke sets off.
        if started && out[0].way == Vec3::ZERO {
            out[0].way = out.get(1).map_or(self.way, |s| s.way);
        }
        out
    }

    /// Goes from `a` to `b`, close together on the surface, making the
    /// dabs between them.
    fn walk(
        &mut self,
        (ta, a): (f32, &Spot),
        (tb, b): (f32, &Spot),
        apart: &dyn Fn(&Spot, &Spot) -> f32,
        look: &mut dyn FnMut(f32) -> (f32, Option<Spot>),
        out: &mut Vec<Spot>,
    ) {
        if let Some(way) = (b.world - a.world).try_normalize() {
            self.way = way;
        }
        let steps = steps(a, b, apart);
        let gone = self.gone.unwrap_or(1.0);
        if gone + steps < 1.0 {
            self.gone = Some(gone + steps);
            return;
        }
        let share = ((1.0 - gone) / steps.max(1e-9)).clamp(0.0, 1.0);
        let spot = look(ta + (tb - ta) * share).1.unwrap_or(*b);
        out.push(Spot {
            way: self.way,
            ..spot
        });
        self.gone = Some((gone + steps - 1.0).clamp(0.0, 1.0));
    }
}

/// How many gaps between dabs lie between `a` and `b`.
fn steps(a: &Spot, b: &Spot, apart: &dyn Fn(&Spot, &Spot) -> f32) -> f32 {
    let steps = apart(a, b) / ((a.gap + b.gap) * 0.5).max(1e-9);
    if steps.is_nan() { 0.0 } else { steps }
}

/// How far apart `a` and `b` are in the world: what [`Trail::go`] measures
/// by for dabs laid on the surface.
pub fn in_the_world(a: &Spot, b: &Spot) -> f32 {
    a.world.distance(b.world)
}

/// How far apart `a` and `b` are on the texture, in texels, by how the
/// triangles of `surface` (placed by `model`) under them lie on a texture
/// `size` texels across: what [`Trail::go`] measures by for dabs laid on
/// the texture.
pub fn on_the_texture(
    surface: &crate::PaintSurface,
    model: glam::Mat4,
    size: f32,
) -> impl Fn(&Spot, &Spot) -> f32 {
    move |a, b| {
        let by = b.world - a.world;
        let on = |triangle: usize| {
            let t = surface.triangles().get(triangle)?;
            let world = t.points.map(|p| model.transform_point3(p));
            let texel = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
            Some(crate::stroke::texel_move(&world, &texel, by)?.length())
        };
        match (on(a.triangle), on(b.triangle)) {
            (Some(p), Some(q)) => (p + q) * 0.5,
            (one, other) => one.or(other).unwrap_or(0.0),
        }
    }
}

/// The spot nearest `at` on screen, within `radius` points, where `hits`
/// finds the shape, when `at` itself is beside it: for painting with the
/// brush's rim. Looks on rings round `at`, then closer where they first
/// meet the shape, so it is quick right beside it, where it matters.
pub fn nearest_on_screen(
    at: Vec2,
    radius: f32,
    hits: &mut dyn FnMut(Vec2) -> bool,
) -> Option<Vec2> {
    if !at.is_finite() || !radius.is_finite() || radius <= 0.0 {
        return None;
    }
    let rings = (radius / 3.0).ceil().clamp(1.0, 8.0);
    let spot = |angle: f32, far: f32| at + Vec2::from_angle(angle) * far;
    for ring in 1..=rings as u32 {
        let (inner, outer) = (
            radius * (ring - 1) as f32 / rings,
            radius * ring as f32 / rings,
        );
        let around = 6 * ring + 2;
        let apart = std::f32::consts::TAU / around as f32;
        // How far out the shape begins at an angle, if this ring meets it.
        let mut begins = |angle: f32| {
            if !hits(spot(angle, outer)) {
                return None;
            }
            let (mut out, mut on) = (inner, outer);
            for _ in 0..6 {
                let half = (out + on) * 0.5;
                if hits(spot(angle, half)) {
                    on = half;
                } else {
                    out = half;
                }
            }
            Some(on)
        };
        let mut best: Option<(f32, f32)> = None;
        for n in 0..around {
            let angle = apart * n as f32;
            if let Some(far) = begins(angle)
                && best.is_none_or(|(f, _)| far < f)
            {
                best = Some((far, angle));
            }
        }
        let Some((mut far, mut angle)) = best else {
            continue;
        };
        let mut by = apart * 0.5;
        for _ in 0..4 {
            for turned in [angle - by, angle + by] {
                if let Some(f) = begins(turned)
                    && f < far
                {
                    (far, angle) = (f, turned);
                }
            }
            by *= 0.5;
        }
        return Some(spot(angle, far));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface given by its depth under each place of a line across the
    /// screen, seen flat: x across the screen is x in the world.
    fn on(depth: impl Fn(f32) -> Option<f32>, gap: f32) -> impl FnMut(Vec2, f32) -> Option<Spot> {
        move |screen, along| {
            Some(Spot {
                screen,
                along,
                world: Vec3::new(screen.x, 0.0, depth(screen.x)?),
                triangle: 0,
                gap,
                way: Vec3::ZERO,
            })
        }
    }

    fn gaps(spots: &[Spot]) -> Vec<f32> {
        spots
            .windows(2)
            .map(|p| in_the_world(&p[0], &p[1]))
            .collect()
    }

    fn go(
        trail: &mut Trail,
        from: f32,
        to: f32,
        find: &mut dyn FnMut(Vec2, f32) -> Option<Spot>,
    ) -> Vec<Spot> {
        let line = (Vec2::new(from, 5.0), Vec2::new(to, 5.0));
        trail.go(line, find, &in_the_world)
    }

    #[test]
    fn dabs_are_as_far_apart_on_any_slope() {
        for slope in [0.0f32, 1.0, 5.7, 20.0] {
            let mut find = on(|x| Some(x * slope), 3.0);
            let spots = go(&mut Trail::default(), 10.0, 90.0, &mut find);
            let length = 80.0 * (1.0 + slope * slope).sqrt();
            assert_eq!(spots.len(), (length / 3.0) as usize + 1, "{slope}");
            assert!(
                gaps(&spots).iter().all(|g| (g - 3.0).abs() < 0.02),
                "{slope}: {:?}",
                gaps(&spots)
            );
            let way = Vec3::new(1.0, 0.0, slope).normalize();
            assert!(spots[1..].iter().all(|s| s.way.distance(way) < 1e-2));
        }
    }

    #[test]
    fn a_stroke_in_many_moves_is_the_stroke_in_one() {
        // Over a hill.
        let hill = |x: f32| Some((x * 0.1).sin() * 30.0);
        let whole = go(&mut Trail::default(), 0.0, 100.0, &mut on(hill, 2.5));
        let mut trail = Trail::default();
        let mut parts = Vec::new();
        for n in 0..40 {
            let at = |n: i32| n as f32 * 2.5;
            parts.extend(go(&mut trail, at(n), at(n + 1), &mut on(hill, 2.5)));
        }
        assert!(whole.len().abs_diff(parts.len()) <= 1);
        for (a, b) in whole.iter().zip(&parts) {
            assert!(a.world.distance(b.world) < 0.4, "{a:?} {b:?}");
        }
    }

    #[test]
    fn a_jump_does_not_count_and_the_stroke_goes_on_at_once() {
        // A step of 500 down at 40, nothing from 60 to 70.
        let step = |x: f32| match x {
            x if x < 40.0 => Some(0.0),
            x if x < 60.0 => Some(-500.0),
            x if x < 70.0 => None,
            _ => Some(0.0),
        };
        let spots = go(&mut Trail::default(), 0.0, 100.0, &mut on(step, 3.0));
        // About one every 3 over the 90 that have a surface.
        assert!((30..=34).contains(&spots.len()), "{}", spots.len());
        let near = |x: f32| spots.iter().any(|s| (s.screen.x - x).abs() < 0.6);
        assert!(near(40.0) && near(70.0), "goes on at once: {spots:?}");
        // Off the shape altogether: nothing, and no harm.
        assert!(go(&mut Trail::default(), 0.0, 100.0, &mut on(|_| None, 3.0)).is_empty());
    }

    #[test]
    fn a_thin_part_is_not_passed_over() {
        let finger = |x: f32| (50.0..54.5).contains(&x).then_some(0.0);
        assert!(!go(&mut Trail::default(), 0.0, 400.0, &mut on(finger, 60.0)).is_empty());
    }

    #[test]
    fn the_nearest_spot_of_a_shape_beside_the_pointer_is_found() {
        // A shape right of a slanting line through the origin.
        let line = Vec2::from_angle(0.4);
        let at = Vec2::new(200.0, 100.0);
        for beside in [0.5, 7.0, 38.0] {
            let mut looked = 0;
            let mut hits = |s: Vec2| {
                looked += 1;
                (s - at).dot(line) >= beside
            };
            let spot = nearest_on_screen(at, 40.0, &mut hits).unwrap();
            assert!((spot.distance(at) - beside).abs() < 0.4, "{beside}: {spot}");
            if beside > 2.0 {
                assert!((spot - at).normalize().dot(line) > 0.98);
            }
            assert!(looked < 600, "{looked} looks");
        }
        assert_eq!(nearest_on_screen(at, 40.0, &mut |_| false), None);
        assert_eq!(nearest_on_screen(Vec2::NAN, 40.0, &mut |_| true), None);
        assert_eq!(nearest_on_screen(at, 0.0, &mut |_| true), None);
    }

    #[test]
    fn broken_numbers_stop() {
        for gap in [0.0, f32::NAN, f32::INFINITY, 1e-30] {
            let spots = go(&mut Trail::default(), 0.0, 50.0, &mut on(|x| Some(x), gap));
            assert!(spots.len() <= MOST);
        }
        assert!(
            go(
                &mut Trail::default(),
                f32::NAN,
                5.0,
                &mut on(|_| Some(0.0), 1.0)
            )
            .is_empty()
        );
        // No move: the first dab only, then none.
        let mut trail = Trail::default();
        assert_eq!(
            go(&mut trail, 5.0, 5.0, &mut on(|_| Some(0.0), 1.0)).len(),
            1
        );
        assert_eq!(
            go(&mut trail, 5.0, 5.0, &mut on(|_| Some(0.0), 1.0)).len(),
            0
        );
    }

    #[test]
    fn on_the_texture_measures_in_texels() {
        let surface = crate::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
        let t = surface.triangles()[0];
        let at = |w: [f32; 3]| Spot {
            screen: Vec2::ZERO,
            along: 0.0,
            world: t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2],
            triangle: 0,
            gap: 1.0,
            way: Vec3::ZERO,
        };
        let (a, b) = ([0.5, 0.3, 0.2], [0.2, 0.2, 0.6]);
        let uv = |w: [f32; 3]| t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
        let apart = on_the_texture(&surface, glam::Mat4::IDENTITY, 512.0)(&at(a), &at(b));
        assert!((apart - uv(a).distance(uv(b)) * 512.0).abs() < 1e-2);
    }
}
