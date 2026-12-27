//! Tests for paint following the model.

use super::*;
use crate::surface::PaintTriangle;
use crate::{Layer, Mask};

/// A square polygon `face` of side 10 at height `z`, cut into two
/// triangles, laid on the texture as the square from `uv` to `uv + side`.
fn square(face: u32, z: f32, uv: Vec2, side: f32) -> Vec<PaintTriangle> {
    let p = [
        Vec3::new(0.0, 0.0, z),
        Vec3::new(10.0, 0.0, z),
        Vec3::new(10.0, 10.0, z),
        Vec3::new(0.0, 10.0, z),
    ];
    let q = [
        uv,
        uv + Vec2::new(side, 0.0),
        uv + Vec2::splat(side),
        uv + Vec2::new(0.0, side),
    ];
    [[0, 1, 2], [0, 2, 3]]
        .into_iter()
        .map(|[a, b, c]| PaintTriangle {
            points: [p[a], p[b], p[c]],
            uvs: [q[a], q[b], q[c]],
            normal: Vec3::Z,
            slot: 0,
            face,
            corners: [a, b, c].map(|i| face * 4 + i as u32),
        })
        .collect()
}

fn surface(squares: &[Vec<PaintTriangle>]) -> PaintSurface {
    PaintSurface::from_triangles(squares.concat())
}

/// The texel in the middle of UV square `uv` .. `uv + side` on a 128 px
/// texture.
fn middle(uv: Vec2, side: f32) -> (u32, u32) {
    let c = uv + Vec2::splat(side / 2.0);
    ((c.x * 128.0) as u32, ((1.0 - c.y) * 128.0) as u32)
}

/// A set of one paint layer with UV square `uv` .. `uv + side` filled in
/// `rgba`, and another square filled in blue.
fn painted(uv: Vec2, side: f32, rgba: [u8; 4], other: Vec2) -> TextureSet {
    let mut set = TextureSet::new(128).unwrap();
    let mut image = Image::new(128).unwrap();
    for (corner, colour) in [(uv, rgba), (other, [0, 0, 255, 255])] {
        let (x0, y1) = ((corner.x * 128.0) as u32, ((1.0 - corner.y) * 128.0) as u32);
        let n = (side * 128.0) as u32;
        for y in y1 - n..y1 {
            for x in x0..x0 + n {
                image.set_pixel(x, y, colour);
            }
        }
    }
    set.layers.push(Layer::paint("Paint", image));
    set
}

const RED: [u8; 4] = [255, 0, 0, 255];
const A: Vec2 = Vec2::new(0.1, 0.1);
const B: Vec2 = Vec2::new(0.6, 0.6);
const OTHER: Vec2 = Vec2::new(0.1, 0.6);

#[test]
fn paint_moves_with_a_polygon_whose_uvs_moved() {
    let before = surface(&[square(7, 0.0, A, 0.2), square(8, 5.0, OTHER, 0.2)]);
    let after = surface(&[square(7, 0.0, B, 0.2), square(8, 5.0, OTHER, 0.2)]);
    let set = painted(A, 0.2, RED, OTHER);
    let shape = |s| Shape {
        id: 1,
        surface: s,
        slots: &[0],
    };
    let moved = follow(&set, &[shape(&before)], &[shape(&after)]).expect("UVs moved");
    let image = moved.layers[0].image().unwrap();
    let (x, y) = middle(B, 0.2);
    assert_eq!(
        image.pixel(x, y),
        RED,
        "the paint is where the polygon went"
    );
    // The unchanged polygon's paint is exactly as it was.
    let old = set.layers[0].image().unwrap();
    for y in 0..128 {
        for x in 0..128 {
            if old.pixel(x, y) == [0, 0, 255, 255] {
                assert_eq!(image.pixel(x, y), old.pixel(x, y));
            }
        }
    }
    // Nothing changed: nothing to do.
    assert!(follow(&set, &[shape(&before)], &[shape(&before)]).is_none());
}

#[test]
fn a_new_polygon_takes_the_paint_nearest_it() {
    let before = surface(&[square(7, 0.0, A, 0.2)]);
    // Polygon 7 is gone; polygon 9 sits just above where it was.
    let after = surface(&[square(9, 0.5, B, 0.2)]);
    let set = painted(A, 0.2, RED, OTHER);
    let shape = |s| Shape {
        id: 1,
        surface: s,
        slots: &[0],
    };
    let moved = follow(&set, &[shape(&before)], &[shape(&after)]).unwrap();
    let (x, y) = middle(B, 0.2);
    assert_eq!(moved.layers[0].image().unwrap().pixel(x, y), RED);
}

#[test]
fn masks_and_layers_in_groups_move_too_and_fills_stay() {
    let before = surface(&[square(7, 0.0, A, 0.2)]);
    let after = surface(&[square(7, 0.0, B, 0.2)]);
    let mut set = painted(A, 0.2, RED, OTHER);
    let mut mask = Mask::new(128, true).unwrap();
    mask.image = set.layers[0].image().unwrap().clone();
    set.layers[0].mask = Some(mask);
    let inner = set.layers.remove(0);
    set.layers.push(Layer::group("Group", vec![inner]));
    set.layers.push(Layer::fill("Fill", [1, 2, 3, 4]));
    let shape = |s| Shape {
        id: 1,
        surface: s,
        slots: &[0],
    };
    let moved = follow(&set, &[shape(&before)], &[shape(&after)]).unwrap();
    let (x, y) = middle(B, 0.2);
    let inner = &moved.layers[0].children().unwrap()[0];
    assert_eq!(inner.image().unwrap().pixel(x, y), RED);
    assert_eq!(inner.mask.as_ref().unwrap().image.pixel(x, y), RED);
    assert_eq!(moved.layers[1], set.layers[1]);
}

#[test]
fn other_objects_and_slots_are_left_alone() {
    let before = surface(&[square(7, 0.0, A, 0.2)]);
    let after = surface(&[square(7, 0.0, B, 0.2)]);
    let set = painted(A, 0.2, RED, OTHER);
    // Another object id: no before to take paint from.
    let a = Shape {
        id: 1,
        surface: &before,
        slots: &[0],
    };
    let b = Shape {
        id: 2,
        surface: &after,
        slots: &[0],
    };
    assert!(follow(&set, &[a], &[b]).is_none());
    // Another slot: not this texture set's.
    let b = Shape {
        id: 1,
        surface: &after,
        slots: &[3],
    };
    assert!(follow(&set, &[a], &[b]).is_none());
}

#[test]
fn the_layout_key_follows_uvs_not_points() {
    let one = surface(&[square(7, 0.0, A, 0.2)]);
    let higher = surface(&[square(7, 9.0, A, 0.2)]);
    let moved = surface(&[square(7, 0.0, B, 0.2)]);
    let key = |s| {
        layout_key(&[Shape {
            id: 1,
            surface: s,
            slots: &[0],
        }])
    };
    assert_eq!(key(&one), key(&higher));
    assert_ne!(key(&one), key(&moved));
}

#[test]
fn the_nearest_point_is_found_on_the_right_triangle() {
    let s = surface(&[square(7, 0.0, A, 0.2), square(8, 50.0, B, 0.2)]);
    let (i, w) = s.closest(Vec3::new(2.0, 3.0, 40.0), &[0]).unwrap();
    assert_eq!(s.triangles()[i].face, 8);
    let t = &s.triangles()[i];
    let at = t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2];
    assert!(at.distance(Vec3::new(2.0, 3.0, 50.0)) < 1e-3, "{at}");
    assert!(s.closest(Vec3::ZERO, &[5]).is_none());
}

#[test]
fn a_polygon_packed_smaller_averages_its_old_texels() {
    // Fine black and white stripes, one texel each, on a polygon made
    // half the size on the texture: grey, not stripes picked at random.
    let before = surface(&[square(7, 0.0, A, 0.25)]);
    let after = surface(&[square(7, 0.0, B, 0.125)]);
    let mut set = TextureSet::new(128).unwrap();
    let mut image = Image::new(128).unwrap();
    for y in 0..128 {
        for x in 0..128 {
            let v = if x % 2 == 0 { 0 } else { 255 };
            image.set_pixel(x, y, [v, v, v, 255]);
        }
    }
    set.layers.push(Layer::paint("Stripes", image));
    let shape = |s| Shape {
        id: 1,
        surface: s,
        slots: &[0],
    };
    let moved = follow(&set, &[shape(&before)], &[shape(&after)]).unwrap();
    let image = moved.layers[0].image().unwrap();
    let (x, y) = middle(B, 0.125);
    for dx in 0..4 {
        let [v, ..] = image.pixel(x + dx, y);
        assert!((90..=165).contains(&v), "grey, not a stripe: {v}");
    }
}

#[test]
fn a_new_polygon_with_an_old_ones_number_takes_the_nearest_paint() {
    // Subdivide makes the shape afresh, numbering its polygons from 0
    // again: a new polygon 7 has nothing to do with the old polygon 7.
    let before = surface(&[square(7, 0.0, A, 0.2), square(8, 5.0, OTHER, 0.2)]);
    let mut renumbered = square(7, 5.0, B, 0.2);
    for t in &mut renumbered {
        t.corners = t.corners.map(|c| c + 100);
    }
    let after = surface(&[renumbered]);
    let set = painted(A, 0.2, RED, OTHER);
    let shape = |s| Shape {
        id: 1,
        surface: s,
        slots: &[0],
    };
    let moved = follow(&set, &[shape(&before)], &[shape(&after)]).unwrap();
    let (x, y) = middle(B, 0.2);
    assert_eq!(
        moved.layers[0].image().unwrap().pixel(x, y),
        [0, 0, 255, 255],
        "it lies where polygon 8 was: blue, not polygon 7's red"
    );
}

/// The surface as one shape with every polygon painted.
fn all(surface: &PaintSurface) -> Shape<'_> {
    Shape {
        id: 1,
        surface,
        slots: &[0],
    }
}

/// A set whose paint covers what `surface` does and no more, red.
fn filled(surface: &PaintSurface, size: u32) -> TextureSet {
    let mut set = TextureSet::new(size).unwrap();
    let mut canvas = crate::StrokeCanvas::new(Image::new(size).unwrap());
    let every: Vec<usize> = (0..surface.triangles().len()).collect();
    let red = crate::Brush {
        color: RED,
        hardness: 1.0,
        flow: 1.0,
        ..crate::Brush::default()
    };
    crate::fill::fill_triangles(&mut canvas, surface, &every, &red);
    let image = canvas.image().clone();
    set.layers.push(Layer::paint("Paint", image));
    set
}

/// How many texels `surface` covers, and how many of them aren't red.
fn faded(set: &TextureSet, surface: &PaintSurface) -> (usize, usize) {
    let cover = covered_by(&[all(surface)], set.size).unwrap();
    let image = set.layers[0].image().unwrap();
    let side = set.size;
    let texels = (0..side * side).map(|i| (i % side, i / side));
    let covered: Vec<_> = texels
        .filter(|(x, y)| cover.at(i64::from(*x), i64::from(*y)))
        .collect();
    let off = covered.iter().filter(|(x, y)| image.pixel(*x, *y) != RED);
    (covered.len(), off.count())
}

#[test]
fn uvs_brought_into_the_square_and_back_out_keep_their_paint() {
    // The painter's review (R7): paint laid where the texture repeats was
    // empty once its piece was moved into the square.
    for away in [
        Vec2::new(1.0, 0.0),
        Vec2::new(-3.0, 2.0),
        Vec2::new(0.7, 0.8),
    ] {
        let outside = surface(&[square(7, 0.0, A + away, 0.3)]);
        let inside = surface(&[square(7, 0.0, B, 0.3)]);
        let set = filled(&outside, 128);
        assert_eq!(faded(&set, &outside).1, 0);
        let moved = follow(&set, &[all(&outside)], &[all(&inside)]).unwrap();
        let (covered, off) = faded(&moved, &inside);
        assert!(covered > 1400 && off == 0, "{away}: {off} of {covered}");
        // Out again, onto a clean texture but for what moves.
        let back = follow(&moved, &[all(&inside)], &[all(&outside)]).unwrap();
        assert_eq!(faded(&back, &outside).1, 0, "{away}");
    }
}

#[test]
fn paint_moved_again_and_again_stays_whole_at_the_edges() {
    // Each move read the empty texels round the piece too, so its edges
    // grew more see-through every time and the seams opened.
    let mut at = Vec2::new(0.1, 0.1);
    let mut now = surface(&[square(7, 0.0, at, 0.3)]);
    let mut set = filled(&now, 128);
    for step in 0..12 {
        at += Vec2::new(0.0231, 0.0178);
        let next = surface(&[square(7, 0.0, at, 0.3)]);
        set = follow(&set, &[all(&now)], &[all(&next)]).unwrap();
        now = next;
        let (covered, off) = faded(&set, &now);
        assert_eq!(off, 0, "step {step}: {off} of {covered}");
    }
}

/// Square 7 at `at` and square 8 at `there`, on one shape.
fn pair(at: Vec2, there: Vec2, side: f32) -> PaintSurface {
    surface(&[square(7, 0.0, at, side), square(8, 5.0, there, side)])
}

fn one(surface: &PaintSurface) -> Shape<'_> {
    Shape {
        id: 1,
        surface,
        slots: &[0],
    }
}

#[test]
fn polygons_laid_over_each_other_are_told_when_their_paint_differs() {
    let set = painted(A, 0.2, RED, OTHER);
    let before = pair(A, OTHER, 0.2);
    let noted = |before: &PaintSurface, after: &PaintSurface, set: &TextureSet| {
        follow_noting(set, &[one(before)], &[one(after)]).unwrap().1
    };
    // Moved to a free place: nothing is lost.
    let unkept = noted(&before, &pair(B, OTHER, 0.2), &set);
    assert_eq!(unkept.shared, 0);
    assert!((unkept.scale - 1.0).abs() < 1e-4, "{unkept:?}");
    // Onto one that stays, and both onto one place.
    let texels = (0.2f32 * 128.0).powi(2) as usize;
    for (to, other) in [(OTHER, OTHER), (B, B)] {
        let shared = noted(&before, &pair(to, other, 0.2), &set).shared;
        assert!(
            shared > texels / 2 && shared <= texels,
            "{shared} of {texels}"
        );
    }
    // Side by side, sharing an edge: no more than a few texels on it.
    let beside = pair(B, B + Vec2::new(0.2, 0.0), 0.2);
    let shared = noted(&before, &beside, &set).shared;
    assert!(shared <= (0.2 * 128.0) as usize, "{shared}");
    // With the same paint on both nothing is lost either
    let same = painted(A, 0.2, [0, 0, 255, 255], OTHER);
    // (but on the squares' very edges, where the paint fades out).
    let shared = noted(&before, &pair(B, B, 0.2), &same).shared;
    assert!(shared <= (0.2 * 128.0) as usize, "{shared}");
    // Nor where they shared their place, and so their paint, before.
    let stacked = noted(&pair(A, A, 0.2), &pair(B, B, 0.2), &set);
    assert!(stacked.shared <= (0.2 * 128.0) as usize, "{stacked:?}");
}

#[test]
fn how_much_smaller_polygons_got_is_told() {
    let set = painted(A, 0.2, RED, OTHER);
    let before = pair(A, OTHER, 0.2);
    for side in [0.05, 0.1, 0.2] {
        let after = pair(B, B + Vec2::new(0.0, 0.21), side);
        let (_, unkept) = follow_noting(&set, &[one(&before)], &[one(&after)]).unwrap();
        assert!((unkept.scale - side / 0.2).abs() < 0.01, "{unkept:?}");
    }
}
