//! Which of two shapes shows where faces of both lie in one plane
//! ([decision 0365](../../../docs/decisions/0365-dangers-first.md)).
//!
//! A copy pasted on its original, a cylinder as high as the cube it
//! stands in, a plane on a floor: their faces are at the same depth, and
//! rounding decided pixel by pixel which was in front, another way in
//! every picture while the view turned. Over a large area that is
//! flashing, which can bring on a seizure.
//!
//! So shapes that touch are given different *levels*, and a shape's faces
//! are drawn a hair nearer for each: [`LEAD_PIXELS`] of a pixel's width,
//! measured straight out from the face, which is more than rounding ever
//! comes to and too little to see. A selected shape is always above those
//! it touches, so it and its outline show whole. A shape that touches
//! nothing has level 0 and is drawn exactly where it is.
//!
//! Only the depth is changed, in the surfaces' own passes: what lies on
//! the surfaces (edges, dots, seams) is hidden behind the faces where
//! they are, as before.

use glam::{Mat4, Vec3};
use mesh::Bounds;

/// How far a level brings a face nearer, in pixels, straight out from the
/// face. A GPU places a triangle's corners to a 256th of a pixel, so two
/// triangles in one plane can differ in depth by as much as moving the
/// plane out by a 181st; this is nearly three times that.
pub(crate) const LEAD_PIXELS: f32 = 1.0 / 64.0;

/// The levels shapes that aren't selected share: more than shapes that
/// all touch each other ever need, bar a heap of them.
const LEVELS: u8 = 8;

/// The highest level of all: a quarter of a pixel, no more.
const HIGHEST: u8 = 15;

/// One placed object, for telling which it touches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    low: Vec3,
    high: Vec3,
    selected: bool,
    /// How many levels above its own its polygons take up (`layers`).
    layers: u8,
}

impl Placed {
    /// An object whose mesh has `bounds`, placed by `model`; `None` when
    /// it has no box, or one that isn't made of real numbers.
    pub(crate) fn new(model: &Mat4, bounds: Option<Bounds>, selected: bool) -> Option<Self> {
        let corners = bounds?.corners().map(|c| model.transform_point3(c));
        if corners.iter().any(|c| !c.is_finite()) {
            return None;
        }
        let low = corners.iter().fold(corners[0], |a, b| a.min(*b));
        let high = corners.iter().fold(corners[0], |a, b| a.max(*b));
        // Shapes set against each other touch, whatever the rounding.
        let near = Vec3::splat(1e-3) + low.abs().max(high.abs()) * 1e-5;
        Some(Self {
            low: low - near,
            high: high + near,
            selected,
            layers: 0,
        })
    }

    /// The same, some of its polygons drawn up to `layers` levels nearer
    /// than the rest (`crate::layers`).
    pub(crate) fn with_layers(self, layers: u8) -> Self {
        Self { layers, ..self }
    }

    /// The levels it takes up when it is at `level`, a bit for each.
    fn takes(&self, level: u8) -> u16 {
        let bits = (1u32 << (self.layers + 1)) - 1;
        (bits << level) as u16
    }

    fn touches(&self, other: &Self) -> bool {
        self.low.cmple(other.high).all() && other.low.cmple(self.high).all()
    }
}

/// The boxes from left to right, by their number.
fn from_the_left(placed: &[Option<Placed>]) -> Vec<(usize, Placed)> {
    let mut order: Vec<(usize, Placed)> = placed
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (i, p)))
        .collect();
    order.sort_by(|a, b| a.1.low.x.total_cmp(&b.1.low.x).then(a.0.cmp(&b.0)));
    order
}

/// Goes through `order` from the left, giving `each` every box with one
/// it touches that came before it, until it says that is enough of them
/// (`false`), and `done` each box after that.
fn touching(
    order: &[(usize, Placed)],
    mut each: impl FnMut(&(usize, Placed), &(usize, Placed)) -> bool,
    mut done: impl FnMut(&(usize, Placed)),
) {
    // Those that reach as far to the right as the one looked at.
    let mut open: Vec<(usize, Placed)> = Vec::new();
    for here in order {
        open.retain(|before| before.1.high.x >= here.1.low.x);
        for before in open.iter().filter(|before| before.1.touches(&here.1)) {
            if !each(here, before) {
                break;
            }
        }
        done(here);
        open.push(*here);
    }
}

/// The lowest level from `least` where `here` takes up none of `taken` (a
/// bit for each).
fn free(here: &Placed, taken: u16, least: u8, most: u8) -> u8 {
    (least..most)
        .find(|level| taken & here.takes(*level) == 0)
        .unwrap_or(most)
}

/// The level of each of `placed`: different for two that touch, and
/// higher for a selected one than for those it touches that aren't.
///
/// What is selected never changes the levels of the rest, so nothing
/// flips behind a shape that is dragged along.
pub(crate) fn levels(placed: &[Option<Placed>]) -> Vec<u8> {
    let mut levels = vec![0u8; placed.len()];
    let order = from_the_left(placed);
    if order.len() < 2 {
        return levels;
    }
    let (selected, rest): (Vec<_>, Vec<_>) = order.iter().copied().partition(|(_, p)| p.selected);
    let taken = std::cell::Cell::new(0u16);
    let found = std::cell::RefCell::new(&mut levels);
    let all = (1u16 << LEVELS) - 1;
    touching(
        &rest,
        |_, before| {
            taken.set(taken.get() | before.1.takes(found.borrow()[before.0]));
            taken.get() & all != all
        },
        |here| {
            found.borrow_mut()[here.0] = free(&here.1, taken.take(), 0, LEVELS - 1);
        },
    );
    if selected.is_empty() {
        return levels;
    }
    // Above everything it touches that isn't selected.
    let mut least = vec![0u8; placed.len()];
    touching(
        &order,
        |here, before| {
            let (above, below) = match (here.1.selected, before.1.selected) {
                (true, false) => (here.0, before),
                (false, true) => (before.0, here),
                _ => return true,
            };
            least[above] = least[above].max(levels[below.0] + below.1.layers + 1);
            true
        },
        |_| {},
    );
    let found = std::cell::RefCell::new(&mut levels);
    touching(
        &selected,
        |_, before| {
            taken.set(taken.get() | before.1.takes(found.borrow()[before.0]));
            true
        },
        |here| {
            found.borrow_mut()[here.0] = free(&here.1, taken.take(), least[here.0], HIGHEST);
        },
    );
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, selected: bool) -> Option<Placed> {
        cube(Vec3::new(x, 0.0, 0.0), 100.0, selected)
    }

    fn cube(middle: Vec3, side: f32, selected: bool) -> Option<Placed> {
        let half = Vec3::splat(side * 0.5);
        let bounds = Bounds::around([-half, half]);
        Placed::new(&Mat4::from_translation(middle), bounds, selected)
    }

    #[test]
    fn shapes_that_touch_nothing_stay_where_they_are() {
        assert_eq!(levels(&[]), [0u8; 0]);
        assert_eq!(levels(&[at(0.0, true)]), [0]);
        assert_eq!(
            levels(&[at(0.0, false), at(200.0, true), at(-150.0, false)]),
            [0; 3]
        );
    }

    #[test]
    fn two_that_touch_differ_and_the_selected_one_is_above() {
        let one = levels(&[at(0.0, false), at(0.0, false)]);
        assert_ne!(one[0], one[1]);
        // Side by side counts: their fronts lie in one plane.
        let beside = levels(&[at(0.0, false), at(100.0, false)]);
        assert_ne!(beside[0], beside[1]);
        for list in [[true, false], [false, true]] {
            let found = levels(&[at(0.0, list[0]), at(0.0, list[1])]);
            let (chosen, other) = if list[0] { (0, 1) } else { (1, 0) };
            assert!(found[chosen] > found[other], "{found:?}");
        }
        // Both selected: still never the same.
        let both = levels(&[at(0.0, true), at(50.0, true)]);
        assert_ne!(both[0], both[1]);
    }

    #[test]
    fn a_shape_with_layers_keeps_all_its_levels_to_itself() {
        let layered = |x: f32, selected: bool, layers: u8| {
            at(x, selected).map(|placed| placed.with_layers(layers))
        };
        for chosen in [[false; 3], [true, false, false], [false, true, true]] {
            let layers = [2, 1, 3];
            let placed: Vec<_> = (0..3)
                .map(|i| layered(i as f32 * 20.0, chosen[i], layers[i]))
                .collect();
            let found = levels(&placed);
            for i in 0..3 {
                for j in 0..i {
                    let (a, b) = (found[i], found[j]);
                    let apart = a > b + layers[j] || b > a + layers[i];
                    assert!(apart, "{found:?}, {chosen:?}");
                    if chosen[i] != chosen[j] {
                        assert_eq!(a > b, chosen[i], "{found:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_shape_dragged_past_others_flips_none_of_them() {
        let row = |x: f32| {
            let mut all: Vec<_> = (0..12).map(|i| at(i as f32 * 100.0, false)).collect();
            all.push(at(x, true));
            levels(&all)
        };
        let before = row(-500.0);
        for step in 0..160 {
            let now = row(-200.0 + step as f32 * 10.0);
            assert_eq!(now[..12], before[..12]);
            for i in 0..12 {
                let apart = (i as f32 * 100.0 - (-200.0 + step as f32 * 10.0)).abs();
                assert!(apart > 100.1 || now[12] > now[i], "{now:?}");
            }
        }
    }

    #[test]
    fn every_two_that_touch_differ_in_a_big_scene() {
        // Tiles in a floor of 30 x 30, each touching eight others.
        let tiles: Vec<_> = (0..900)
            .map(|i| {
                let place = Vec3::new((i % 30) as f32, (i / 30) as f32, 0.0) * 100.0;
                cube(place, 100.0, i % 7 == 0)
            })
            .collect();
        let found = levels(&tiles);
        for (i, a) in tiles.iter().enumerate() {
            for (j, b) in tiles.iter().enumerate().skip(i + 1) {
                let (Some(a), Some(b)) = (a, b) else { continue };
                if a.touches(b) {
                    assert_ne!(found[i], found[j], "{i} and {j}");
                    if a.selected != b.selected {
                        assert_eq!(found[i] > found[j], a.selected);
                    }
                }
            }
        }
        assert!(found.iter().all(|l| *l <= HIGHEST));
    }

    #[test]
    fn a_heap_and_broken_boxes_are_survived() {
        let heap: Vec<_> = (0..400).map(|i| at(0.0, i % 2 == 0)).collect();
        assert!(levels(&heap).iter().all(|l| *l <= HIGHEST));
        let nowhere = Mat4::from_translation(Vec3::splat(f32::NAN));
        let bounds = Bounds::around([Vec3::ZERO, Vec3::ONE]);
        assert_eq!(Placed::new(&nowhere, bounds, false), None);
        assert_eq!(Placed::new(&Mat4::IDENTITY, None, false), None);
        assert_eq!(levels(&[None, at(0.0, true), None]), [0; 3]);
    }
}
