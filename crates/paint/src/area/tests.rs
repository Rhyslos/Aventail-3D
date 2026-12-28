use super::*;
use crate::brush::Brush;
use crate::fill::{fill_triangles, pieces};
use crate::image::Image;
use crate::stroke::StrokeCanvas;

const SIZE: u32 = 256;

fn cube() -> PaintSurface {
    PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh())
}

fn middle(surface: &PaintSurface, triangle: usize) -> (u32, u32) {
    let uvs = surface.triangles()[triangle].uvs;
    let uv = (uvs[0] + uvs[1] + uvs[2]) / 3.0;
    let side = SIZE as f32;
    ((uv.x * side) as u32, ((1.0 - uv.y) * side) as u32)
}

/// What filling the whole cube paints, kept to `area`.
fn filled(surface: &PaintSurface, area: Option<Area>) -> Image {
    let mut canvas = StrokeCanvas::new(Image::new(SIZE).unwrap());
    canvas.stay_on(area.map(Arc::new));
    let all: Vec<usize> = (0..surface.triangles().len()).collect();
    fill_triangles(&mut canvas, surface, &all, &Brush::default());
    canvas.image().clone()
}

#[test]
fn paint_stays_on_one_piece_and_covers_all_of_it() {
    let cube = cube();
    let belongs = pieces(&cube);
    let areas = Arc::new(Areas::of(
        [(&cube, &[0u32][..], belongs.clone())],
        SIZE,
        false,
    ));
    let number = areas.number(0, 0).unwrap();
    let painted = filled(&cube, Some(areas.area(vec![number])));
    for (t, piece) in belongs.iter().enumerate() {
        let (x, y) = middle(&cube, t);
        let there = painted.pixel(x, y)[3] > 0;
        assert_eq!(there, *piece == belongs[0], "triangle {t}");
    }
    // Every texel of the piece takes all the paint it would have without.
    let free = filled(&cube, None);
    let own: Vec<usize> = (0..belongs.len())
        .filter(|t| belongs[*t] == belongs[0])
        .collect();
    let mut alone = StrokeCanvas::new(Image::new(SIZE).unwrap());
    fill_triangles(&mut alone, &cube, &own, &Brush::default());
    // (But for a rim texel whose middle lies on the piece beside it.)
    let map = crate::PieceMap::of([(&cube, &[0u32][..])], SIZE);
    let (x, y) = middle(&cube, 0);
    let own_piece = map.at(x, y);
    let mut count = 0;
    for i in 0..SIZE * SIZE {
        let (x, y) = (i % SIZE, i / SIZE);
        if map.at(x, y) != own_piece {
            assert_eq!(painted.pixel(x, y)[3], 0, "{x} {y} is another's");
        } else if alone.image().pixel(x, y)[3] > 0 {
            count += 1;
            assert_eq!(painted.pixel(x, y), free.pixel(x, y), "{x} {y}");
        } else {
            assert_eq!(painted.pixel(x, y)[3], 0, "{x} {y} is beside it");
        }
    }
    assert!(count > 100, "{count}");
}

#[test]
fn polygons_side_by_side_meet_without_a_gap_or_an_overlap() {
    // A plane of many polygons is one piece: half of it is chosen.
    let grid = mesh::PrimitiveKind::Plane.standard().mesh();
    let surface = PaintSurface::of(&grid);
    let half = |t: &crate::surface::PaintTriangle| usize::from(t.face.is_multiple_of(2));
    let belongs: Vec<usize> = surface.triangles().iter().map(half).collect();
    let areas = Arc::new(Areas::of([(&surface, &[0u32][..], belongs)], SIZE, true));
    let (one, two) = (areas.area(vec![1]), areas.area(vec![2]));
    let both = areas.area(vec![1, 2]);
    for i in 0..SIZE * SIZE {
        let (x, y) = (i % SIZE, i / SIZE);
        let either = one.holds(x, y) || two.holds(x, y);
        assert_eq!(either, both.holds(x, y), "{x} {y}");
    }
}

#[test]
fn pieces_on_top_of_each_other_can_both_be_painted() {
    let cube = cube();
    let belongs = pieces(&cube);
    let shape = || (&cube, &[0u32][..], belongs.clone());
    let areas = Arc::new(Areas::of([shape(), shape()], SIZE, false));
    let (a, b) = (areas.number(0, 0).unwrap(), areas.number(1, 0).unwrap());
    assert_ne!(a, b, "two shapes");
    let (x, y) = middle(&cube, 0);
    for number in [a, b] {
        assert!(areas.area(vec![number]).holds(x, y), "{number}");
    }
    // Off the texture, and what isn't there.
    let area = areas.area(vec![a]);
    assert!(!area.holds(SIZE, 0) && !area.holds(0, SIZE));
    assert_eq!(areas.number(0, 9999), None);
    assert_eq!(areas.number(7, 0), None);
    assert!(!areas.area(Vec::new()).holds(x, y));
}

#[test]
fn another_materials_triangles_have_no_number() {
    let cube = cube();
    let areas = Areas::of([(&cube, &[3u32][..], pieces(&cube))], SIZE, false);
    assert_eq!(areas.number(0, 0), None);
}

#[test]
fn a_part_is_what_hangs_together() {
    let cube = cube();
    let one = parts(&cube);
    assert!(one.iter().all(|p| *p == one[0]), "a cube is one part");
    // Two cubes in one shape, sharing no point.
    let far = cube.triangles().iter().map(|t| {
        let mut t = *t;
        t.points = t.points.map(|p| p + glam::Vec3::X * 500.0);
        t.corners = t.corners.map(|c| c + 1000);
        t
    });
    let both: Vec<_> = cube.triangles().iter().copied().chain(far).collect();
    let count = cube.triangles().len();
    let two = parts(&PaintSurface::from_triangles(both));
    assert!(two[..count].iter().all(|p| *p == two[0]));
    assert!(two[count..].iter().all(|p| *p == two[count]));
    assert_ne!(two[0], two[count]);
}

#[test]
fn an_area_of_another_size_is_ignored() {
    let cube = cube();
    let areas = Arc::new(Areas::of([(&cube, &[0u32][..], pieces(&cube))], 128, false));
    let painted = filled(&cube, Some(areas.area(Vec::new())));
    assert_eq!(painted, filled(&cube, None));
}
