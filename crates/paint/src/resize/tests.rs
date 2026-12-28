//! Tests for changing a texture set's size.

use super::*;
use crate::fill::FillBy;
use crate::set::DabRecord;
use crate::set::FillRecord;
use crate::surface::PaintSurface;
use mesh::PrimitiveKind;

fn cube() -> PaintSurface {
    PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
}

fn shape(surface: &PaintSurface) -> Shape<'_> {
    Shape {
        id: 1,
        surface,
        slots: &[0],
    }
}

fn stroke(kind: BrushKind, dabs: Vec<DabRecord>, fills: Vec<FillRecord>) -> Arc<StrokeRecord> {
    Arc::new(StrokeRecord {
        kind,
        color: [200, 30, 30, 255],
        hardness: 1.0,
        flow: 1.0,
        through: false,
        dabs,
        fills,
        figures: Vec::new(),
        tip: crate::tip::Tip::Round,
        alignment: Default::default(),
        laying: Default::default(),
        grain: 0.0,
        seed: 0,
        locked: false,
        form: Default::default(),
        picture: None,
        repeats: false,
    })
}

/// A layer painted from `strokes` at `size`, as painting would leave it.
fn painted_layer(strokes: Vec<Arc<StrokeRecord>>, size: u32, s: &PaintSurface) -> Layer {
    let image = repaint(&strokes, size, &shape(s)).unwrap();
    let mut layer = Layer::paint("Paint", image);
    layer.strokes = strokes;
    layer
}

/// `image` resized as a picture, lying on nothing.
fn resample(image: &Image, size: u32) -> Option<Image> {
    let mut set = TextureSet::new(image.size())?;
    set.layers = vec![Layer::paint("Picture", image.clone())];
    resized(&set, size, &[])?.layers[0].image().cloned()
}

/// How many texels along a row through texel row `y` change sharply
/// (by more than half) from the one before: a crisp edge has one.
fn hard_steps(image: &Image, y: u32) -> (usize, usize) {
    let (mut sharp, mut soft) = (0, 0);
    for x in 1..image.size() {
        let a = image.pixel(x - 1, y)[3] as i32;
        let b = image.pixel(x, y)[3] as i32;
        let d = (a - b).abs();
        if d > 128 {
            sharp += 1;
        } else if d > 10 {
            soft += 1;
        }
    }
    (sharp, soft)
}

#[test]
fn a_layer_painted_with_strokes_is_painted_again_crisp_at_the_new_size() {
    let s = cube();
    // A flat dab and a polygon fill: both kept as strokes.
    let flat = DabRecord::flat(Vec2::new(0.5, 0.5), 0.05, 1.0);
    let front = s.triangles()[0].face;
    let strokes = vec![
        stroke(BrushKind::Paint, vec![flat], Vec::new()),
        stroke(
            BrushKind::Paint,
            Vec::new(),
            vec![FillRecord {
                face: front,
                by: FillBy::Polygon,
            }],
        ),
    ];
    let mut set = TextureSet::new(64).unwrap();
    set.layers.push(painted_layer(strokes.clone(), 64, &s));
    let bigger = resized(&set, 256, &[shape(&s)]).unwrap();
    assert_eq!(bigger.size, 256);
    let again = repaint(&strokes, 256, &shape(&s)).unwrap();
    let got = bigger.layers[0].image().unwrap();
    for y in (0..256).step_by(7) {
        for x in (0..256).step_by(7) {
            assert_eq!(got.pixel(x, y), again.pixel(x, y), "({x}, {y})");
        }
    }
    // The strokes are kept for next time.
    assert_eq!(bigger.layers[0].strokes, strokes);
}

#[test]
fn a_3d_dab_is_painted_again_where_it_was() {
    let s = cube();
    // A dab on the front of the cube, seen from in front.
    let dab = DabRecord {
        at: Vec3::new(0.0, -50.0, 50.0),
        toward: Vec3::NEG_Y,
        radius: 10.0,
        strength: 1.0,
        way: Vec3::ZERO,
        mirrored: false,
        lean: Vec2::ZERO,
        sprout: crate::Sprout::None,
    };
    let strokes = vec![stroke(BrushKind::Paint, vec![dab], Vec::new())];
    let small = repaint(&strokes, 128, &shape(&s)).unwrap();
    let big = repaint(&strokes, 512, &shape(&s)).unwrap();
    let count = |i: &Image| {
        let mut n = 0usize;
        for y in 0..i.size() {
            for x in 0..i.size() {
                n += usize::from(i.pixel(x, y)[3] > 128);
            }
        }
        n
    };
    let (a, b) = (count(&small), count(&big));
    assert!(a > 10, "{a}");
    // Four times the size across: about sixteen times the texels.
    let ratio = b as f32 / a as f32;
    assert!((12.0..20.0).contains(&ratio), "{a} → {b}: {ratio}");
}

#[test]
fn layers_that_strokes_dont_explain_are_resized_as_pictures() {
    let s = cube();
    // An imported picture: no strokes.
    let mut image = Image::new(64).unwrap();
    for y in 0..64 {
        for x in 0..32 {
            image.set_pixel(x, y, [0, 200, 0, 255]);
        }
    }
    let mut set = TextureSet::new(64).unwrap();
    set.layers.push(Layer::paint("Picture", image.clone()));
    // A painted layer changed after its strokes (as by an import on top).
    let flat = DabRecord::flat(Vec2::new(0.5, 0.5), 0.05, 1.0);
    let mut changed = painted_layer(
        vec![stroke(BrushKind::Paint, vec![flat], Vec::new())],
        64,
        &s,
    );
    changed.image_mut().unwrap().set_pixel(3, 3, [1, 2, 3, 255]);
    set.layers.push(changed);
    let bigger = resized(&set, 128, &[shape(&s)]).unwrap();
    let picture = bigger.layers[0].image().unwrap();
    assert_eq!(picture.pixel(10, 64)[1], 200);
    assert_eq!(picture.pixel(100, 64)[3], 0);
    // The changed pixel came along, enlarged.
    assert!(bigger.layers[1].image().unwrap().pixel(6, 6)[3] > 0);
}

#[test]
fn smaller_is_averaged_and_bigger_keeps_edges_sharper_by_repainting() {
    let s = cube();
    // Stripes one texel wide: smaller, they average to grey.
    let mut image = Image::new(64).unwrap();
    for y in 0..64 {
        for x in (0..64).step_by(2) {
            image.set_pixel(x, y, [255, 255, 255, 255]);
        }
    }
    let half = resample(&image, 32).unwrap();
    let [_, _, _, a] = half.pixel(10, 10);
    assert!((100..=155).contains(&a), "{a}");
    // A filled polygon enlarged: repainted, its edge stays one texel
    // sharp; as a picture it would soften over several.
    let front = s.triangles()[0].face;
    let fill = stroke(
        BrushKind::Paint,
        Vec::new(),
        vec![FillRecord {
            face: front,
            by: FillBy::Polygon,
        }],
    );
    let mut set = TextureSet::new(64).unwrap();
    set.layers.push(painted_layer(vec![fill], 64, &s));
    let big = resized(&set, 512, &[shape(&s)]).unwrap();
    let image = big.layers[0].image().unwrap();
    let row = (0..512)
        .find(|&y| (0..512).any(|x| image.pixel(x, y)[3] > 0))
        .unwrap()
        + 20;
    let (sharp, soft) = hard_steps(image, row);
    assert!(sharp >= 2 && soft <= 2, "sharp {sharp}, soft {soft}");
    let blurred = resample(set.layers[0].image().unwrap(), 512).unwrap();
    let (_, soft) = hard_steps(&blurred, row);
    assert!(soft > 4, "a picture enlarged softens: {soft}");
}

#[test]
fn several_objects_or_unrepeatable_strokes_resize_as_pictures() {
    let s = cube();
    let flat = DabRecord::flat(Vec2::new(0.5, 0.5), 0.05, 1.0);
    let blur = vec![stroke(BrushKind::Blur, vec![flat], Vec::new())];
    assert!(repaint(&blur, 64, &shape(&s)).is_none());
    let mut set = TextureSet::new(64).unwrap();
    set.layers.push(painted_layer(
        vec![stroke(BrushKind::Paint, vec![flat], Vec::new())],
        64,
        &s,
    ));
    // Two objects share it: which the dabs belong to is unknown.
    let two = [shape(&s), shape(&s)];
    let resized_two = resized(&set, 128, &two).unwrap();
    assert_eq!(resized_two.size, 128);
    assert!(!resized_two.layers[0].image().unwrap().is_empty());
}

/// Everything about a set but its size is the same at another size: the
/// glow's brightness went back to 1 (the December 2026 review's C16).
#[test]
fn a_new_size_changes_nothing_but_the_size() {
    let mut set = TextureSet::new(64).unwrap();
    set.realism = true;
    set.glow_strength = 5.0;
    set.layers.push(Layer::fill("Lamp", [255, 200, 90, 255]));
    let bigger = resized(&set, 128, &[]).unwrap();
    assert_eq!((bigger.size, bigger.glow_strength), (128, 5.0));
    // And back again: the very same set.
    assert_eq!(resized(&bigger, 64, &[]).unwrap(), set);
    assert!(resized(&set, 7, &[]).is_none());
}

/// A big square body lying flat, and a small square on another height, each
/// on its own place of the texture.
fn body_and_handle(handle: Vec2) -> PaintSurface {
    let square = |face: u32, at: Vec3, side: f32, uv: Vec2, room: f32| {
        let corner = |x: f32, y: f32| at + Vec3::new(x * side, y * side, 0.0);
        let place = |x: f32, y: f32| uv + Vec2::new(x, y) * room;
        [
            [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
            [(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)],
        ]
        .map(|t| crate::surface::PaintTriangle {
            points: t.map(|(x, y)| corner(x, y)),
            uvs: t.map(|(x, y)| place(x, y)),
            normal: Vec3::Z,
            slot: 0,
            face,
            corners: t.map(|(x, y)| face * 4 + (x + y * 2.0) as u32),
        })
    };
    let body = square(0, Vec3::new(-50.0, -50.0, 0.0), 100.0, Vec2::ZERO, 0.8);
    let handle = square(1, Vec3::new(-6.0, -6.0, 4.0), 12.0, handle, 0.1);
    PaintSurface::from_triangles([body, handle].concat())
}

/// How many texels of the body's part of the texture are red.
fn red_on_the_body(image: &Image) -> usize {
    let n = image.size() * 8 / 10;
    let texels = (0..n * n).map(|i| (i % n, image.size() - 1 - i / n));
    let red = |(x, y): &(u32, u32)| {
        let p = image.pixel(*x, *y);
        p[0] > 230 && p[1] < 60
    };
    texels.filter(red).count()
}

#[test]
fn a_new_size_paints_nothing_on_parts_that_were_hidden() {
    // The painter's review (R4): a dab on the handle in front of a body
    // filled grey put 18,472 red texels on the body, hidden behind it.
    let surface = body_and_handle(Vec2::splat(0.85));
    let shape = shape(&surface);
    let grey = Arc::new(StrokeRecord {
        color: [200, 200, 200, 255],
        ..(*stroke(
            BrushKind::Paint,
            vec![],
            vec![FillRecord {
                face: 0,
                by: FillBy::Material,
            }],
        ))
        .clone()
    });
    let dab = DabRecord {
        at: Vec3::new(0.0, 0.0, 4.0),
        toward: Vec3::Z,
        radius: 5.0,
        strength: 1.0,
        way: Vec3::X,
        mirrored: false,
        lean: Vec2::ZERO,
        sprout: crate::Sprout::None,
    };
    // Through both, as Camera's dabs go; the body was hidden.
    let red = StrokeRecord {
        color: [255, 0, 0, 255],
        alignment: crate::Alignment::Camera,
        ..(*stroke(BrushKind::Paint, vec![dab], vec![])).clone()
    };
    let strokes = vec![Arc::clone(&grey), Arc::new(red)];
    let both = repaint(&strokes, 1024, &shape).unwrap();
    assert!(red_on_the_body(&both) > 1000, "the strokes alone reach it");
    let mut image = both;
    let filled = repaint(&[grey], 1024, &shape).unwrap();
    for i in 0..820u32 * 820 {
        let (x, y) = (i % 820, 1023 - i / 820);
        image.set_pixel(x, y, filled.pixel(x, y));
    }
    let mut set = TextureSet::new(1024).unwrap();
    set.layers = vec![Layer::paint("Paint", image)];
    set.layers[0].strokes = strokes;
    for size in [2048, 512] {
        let out = resized(&set, size, &[shape]).unwrap();
        let image = out.layers[0].image().unwrap();
        assert_eq!(red_on_the_body(image), 0, "at {size}");
        // The handle's dab is there, and crisp when bigger.
        let middle = (size as f32 * 0.9) as u32;
        assert_eq!(image.pixel(middle, size - middle), [255, 0, 0, 255]);
        if size == 2048 {
            let (sharp, soft) = hard_steps_red(image, size - middle);
            // (Each edge smoothed over one texel, decision 0337.)
            assert!(sharp <= 2 && soft <= 2, "painted again: {sharp} {soft}");
        }
    }
}

/// [`hard_steps`] between grey and red.
fn hard_steps_red(image: &Image, y: u32) -> (usize, usize) {
    let (mut sharp, mut soft) = (0, 0);
    let from = image.size() * 855 / 1000;
    for x in from..image.size() * 945 / 1000 {
        let d = image.pixel(x - 1, y)[1].abs_diff(image.pixel(x, y)[1]);
        sharp += usize::from(d > 100);
        soft += usize::from((10..=100).contains(&d));
    }
    (sharp, soft)
}

#[test]
fn a_new_size_keeps_the_smallest_detail_the_strokes_dont_explain() {
    // Painted on the texture, then moved with its piece: the strokes put it
    // where it was. It was lost, being under 1% of the paint.
    let surface = body_and_handle(Vec2::splat(0.85));
    let strokes = vec![stroke(
        BrushKind::Paint,
        vec![],
        vec![FillRecord {
            face: 0,
            by: FillBy::Material,
        }],
    )];
    let mut layer = painted_layer(strokes, 1024, &surface);
    let detail = [20, 240, 30, 255];
    for i in 0..9 {
        layer
            .image_mut()
            .unwrap()
            .set_pixel(300 + i % 3, 700 + i / 3, detail);
    }
    let mut set = TextureSet::new(1024).unwrap();
    set.layers = vec![layer];
    let bigger = resized(&set, 2048, &[shape(&surface)]).unwrap();
    let image = bigger.layers[0].image().unwrap();
    assert_eq!(image.pixel(603, 1403), detail);
    assert_eq!(image.pixel(640, 1403), [200, 30, 30, 255]);
    let smaller = resized(&set, 512, &[shape(&surface)]).unwrap();
    assert_ne!(
        smaller.layers[0].image().unwrap().pixel(150, 350),
        [200, 30, 30, 255]
    );
}

#[test]
fn pieces_resized_as_a_picture_stay_whole_at_their_edges() {
    // The empty texels round a piece were averaged in, so its edges came
    // out see-through and the seams opened.
    let surface = body_and_handle(Vec2::new(0.8503, 0.8507));
    let mut layer = painted_layer(
        vec![stroke(
            BrushKind::Paint,
            vec![],
            vec![FillRecord {
                face: 0,
                by: FillBy::Material,
            }],
        )],
        512,
        &surface,
    );
    layer.strokes.clear();
    let mut set = TextureSet::new(512).unwrap();
    set.layers = vec![layer];
    for size in [128, 256, 1024, 2048] {
        let out = resized(&set, size, &[shape(&surface)]).unwrap();
        let image = out.layers[0].image().unwrap();
        for t in surface.triangles() {
            // Every texel whose middle lies on a piece.
            let texel = t.uvs.map(|uv| Vec2::new(uv.x, 1.0 - uv.y) * size as f32);
            for i in 0..size * size {
                let p = Vec2::new((i % size) as f32 + 0.5, (i / size) as f32 + 0.5);
                let inside = crate::surface::barycentric(p, texel)
                    .is_some_and(|w| w.iter().all(|w| *w >= 0.0));
                if inside {
                    let shown = image.pixel(i % size, i / size);
                    assert_eq!(shown, [200, 30, 30, 255], "{p} at {size}");
                }
            }
        }
    }
}

/// The painter's review (R14): what a fill of the whole material covered
/// was painted again under it, and a layer blurred before one couldn't be.
#[test]
fn what_a_whole_fill_covered_is_left_out() {
    let surface = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let shape = shape(&surface);
    let dab = DabRecord::flat(Vec2::new(0.5, 0.5), 0.05, 1.0);
    let fill = |by, colour: [u8; 4]| {
        let fill = FillRecord { face: 0, by };
        Arc::new(StrokeRecord {
            color: colour,
            ..(*stroke(BrushKind::Paint, vec![], vec![fill])).clone()
        })
    };
    let under = stroke(BrushKind::Paint, vec![dab], vec![]);
    let blur = stroke(BrushKind::Blur, vec![dab], vec![]);
    let whole = fill(FillBy::Material, [10, 200, 60, 255]);
    let over = stroke(
        BrushKind::Paint,
        vec![DabRecord::flat(Vec2::new(0.3, 0.4), 0.05, 1.0)],
        vec![],
    );
    let all = |strokes: &[Arc<StrokeRecord>]| repaint(strokes, 256, &shape);
    let short = all(&[Arc::clone(&whole), Arc::clone(&over)]).unwrap();
    let long = all(&[Arc::clone(&under), blur.clone(), whole, over.clone()]).unwrap();
    assert!(short == long);
    // Not one that shows what is under it, nor one of a single polygon.
    assert!(all(&[blur.clone(), fill(FillBy::Material, [10, 200, 60, 90])]).is_none());
    assert!(all(&[blur, fill(FillBy::Polygon, [10, 200, 60, 255]), over]).is_none());
}

/// Stop asked between strokes ends it (R14: it worked on to the end).
#[test]
fn told_to_stop_it_stops() {
    let surface = PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let shape = shape(&surface);
    let dab = DabRecord::flat(Vec2::new(0.5, 0.5), 0.05, 1.0);
    let strokes = vec![stroke(BrushKind::Paint, vec![dab], vec![]); 50];
    let mut set = TextureSet::new(256).unwrap();
    set.layers = vec![painted_layer(strokes.clone(), 256, &surface)];
    let watch = Arc::new(mesh::watch::Watch::default());
    watch.stop();
    mesh::watch::watched(&watch, || {
        assert!(repaint(&strokes, 256, &shape).is_none());
        assert!(resized(&set, 512, &[shape]).is_none());
    });
    assert!(resized(&set, 512, &[shape]).is_some());
}

/// Strokes on a locked layer keep it crisp at another size too, and a
/// locked fill hides nothing painted before it.
#[test]
fn strokes_on_a_locked_layer_are_painted_again_as_they_were() {
    let s = cube();
    let front = s.triangles()[0].face;
    // In the middle of a UV piece.
    let [a, b, c] = s.triangles()[0].uvs;
    let long = [(a, b), (b, c), (c, a)].into_iter();
    let (a, b) = long
        .max_by(|p, q| p.0.distance(p.1).total_cmp(&q.0.distance(q.1)))
        .unwrap();
    let middle = (a + b) * 0.5;
    let dab = DabRecord::flat(middle, 0.05, 1.0);
    let at = |size: u32| {
        let at = |v: f32| (v * size as f32) as u32;
        (at(middle.x), at(1.0 - middle.y))
    };
    let first = stroke(BrushKind::Paint, vec![dab], Vec::new());
    let everywhere = FillRecord {
        face: front,
        by: FillBy::Material,
    };
    let mut fill = (*stroke(BrushKind::Paint, Vec::new(), vec![everywhere])).clone();
    fill.color = [20, 30, 200, 255];
    fill.locked = true;
    let mut set = TextureSet::new(128).unwrap();
    set.layers = vec![painted_layer(vec![first, Arc::new(fill)], 128, &s)];
    let image = set.layers[0].image().unwrap();
    let (x, y) = at(128);
    assert_eq!(image.pixel(x, y), [20, 30, 200, 255]);
    assert_eq!(image.pixel(x + 12, y)[3], 0, "only where the dab was");
    let bigger = resized(&set, 512, &[shape(&s)]).unwrap();
    let image = bigger.layers[0].image().unwrap();
    let (x, y) = at(512);
    assert_eq!(image.pixel(x, y), [20, 30, 200, 255]);
    let (sharp, _) = hard_steps(image, y);
    assert_eq!(sharp, 2, "crisp on both sides");
}
