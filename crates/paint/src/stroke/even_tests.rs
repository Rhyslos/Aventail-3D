//! That paint lands evenly whatever angle the model is seen from
//! (decision 0333): dabs and strokes painted from many angles, measured
//! on the surface.

use super::tests::{cube, look_at, painted, perspective, sized_on, texels_on};
use super::*;
use crate::set::{DabRecord, StrokeRecord};
use crate::surface::{PaintTriangle, barycentric};
use crate::trail::{Spot, Trail, in_the_world, on_the_texture};
use crate::{Alignment, Tip};
use mesh::PrimitiveKind;
use std::sync::Arc;

/// The size of the views painted through, in points.
const VIEW: f32 = 800.0;
/// Half the views' angle, up and down.
const HALF: f32 = 0.2;

/// A camera 400 cm from `target`, `degrees` round it to the side of
/// straight in front.
fn seen_from(target: Vec3, degrees: f32) -> View {
    let a = degrees.to_radians();
    let eye = target + Vec3::new(a.sin(), -a.cos(), 0.0) * 400.0;
    View {
        view_projection: perspective(HALF * 2.0, 1.0, 1.0, 5000.0) * look_at(eye, target, Vec3::Z),
        size: Vec2::splat(VIEW),
        eye,
        forward: (target - eye).normalize(),
        flat: false,
    }
}

/// How a test's brush is measured.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Size {
    /// Points on screen.
    Viewport(f32),
    /// Centimetres on the surface.
    Object(f32),
    /// Texels.
    Texture(f32),
}

/// A shape, a view of it and a brush, as the workbench puts them together.
struct Painter<'a> {
    surface: &'a PaintSurface,
    view: View,
    depth: DepthMap,
    brush: Brush,
    size: Size,
    texture: u32,
}

impl<'a> Painter<'a> {
    fn new(surface: &'a PaintSurface, view: View, brush: Brush, size: Size) -> Self {
        let depth = DepthMap::of(surface, Mat4::IDENTITY, &view);
        Self {
            surface,
            view,
            depth,
            brush,
            size,
            texture: 1024,
        }
    }

    /// What lies under a spot of the screen.
    fn under(&self, screen: Vec2, along: f32) -> Option<Spot> {
        let far = self.view.unproject(screen, 0.5)?;
        let way = (far - self.view.eye).normalize();
        let (d, triangle) = self.surface.hit(self.view.eye, way)?;
        let world = self.view.eye + way * d;
        let on_texture = self.brush.alignment == Alignment::Uv;
        let units = if on_texture {
            self.texels(triangle)
        } else {
            1.0
        };
        Some(Spot {
            screen,
            along,
            world,
            triangle,
            gap: self.brush.spacing * 2.0 * self.radius(world, triangle) * units,
            way: Vec3::ZERO,
        })
    }

    fn texels(&self, triangle: usize) -> f32 {
        let t = &self.surface.triangles()[triangle];
        crate::surface::texels_per_unit(t, Mat4::IDENTITY, self.texture as f32).unwrap()
    }

    /// How many world units a point spans at `world`.
    fn point(&self, world: Vec3) -> f32 {
        (world - self.view.eye).dot(self.view.forward) * HALF.tan() * 2.0 / VIEW
    }

    fn radius(&self, world: Vec3, triangle: usize) -> f32 {
        match self.size {
            Size::Viewport(r) => r * self.point(world),
            Size::Object(r) => r,
            Size::Texture(r) => r / self.texels(triangle),
        }
    }

    fn dab(&self, spot: &Spot, seed: u32) -> Dab {
        let world_radius = self.radius(spot.world, spot.triangle);
        Dab {
            screen: spot.screen,
            world: spot.world,
            radius: world_radius / self.point(spot.world),
            world_radius,
            strength: 1.0,
            angle: 0.0,
            way: spot.way,
            seed,
            lean: Vec2::ZERO,
            mirrored: false,
            gone: 0.0,
            sprout: crate::Sprout::None,
        }
    }

    fn paint(&self, spots: &[Spot]) -> Image {
        let mut canvas = StrokeCanvas::new(Image::new(self.texture).unwrap());
        let jobs: Vec<DabJob<'_>> = spots
            .iter()
            .enumerate()
            .map(|(n, spot)| {
                let dab = self.dab(spot, n as u32);
                DabJob {
                    target: Target {
                        surface: self.surface,
                        slots: &[0],
                        model: Mat4::IDENTITY,
                        view: &self.view,
                        depth: Some(&self.depth),
                    },
                    brush: Brush {
                        radius: dab.radius,
                        ..self.brush
                    },
                    dab,
                    laying: Laying::Along,
                }
            })
            .collect();
        paint_dabs(&mut canvas, &jobs);
        canvas.image().clone()
    }

    fn one(&self, at: Vec3) -> Image {
        let screen = self.view.screen(at).unwrap().0;
        self.paint(&[self.under(screen, 0.0).unwrap()])
    }

    /// The spots of a stroke between two places, straight on screen.
    fn spots(&self, from: Vec3, to: Vec3) -> Vec<Spot> {
        let on_screen = |p: Vec3| self.view.screen(p).unwrap().0;
        let line = (on_screen(from), on_screen(to));
        let mut find = |s: Vec2, t: f32| self.under(s, t);
        if self.brush.alignment == Alignment::Uv {
            let apart = on_the_texture(self.surface, Mat4::IDENTITY, self.texture as f32);
            Trail::default().go(line, &mut find, &apart)
        } else {
            Trail::default().go(line, &mut find, &in_the_world)
        }
    }

    fn stroke(&self, from: Vec3, to: Vec3) -> Image {
        self.paint(&self.spots(from, to))
    }
}

fn brush(alignment: Alignment) -> Brush {
    Brush {
        alignment,
        hardness: 1.0,
        color: [255, 0, 0, 255],
        ..Brush::default()
    }
}

/// Every texel of `image` on the cube's front painted at least `alpha`,
/// by where it lies: across and up, in centimetres.
fn on_the_front(image: &Image, alpha: u8) -> Vec<Vec2> {
    let surface = cube();
    let size = image.size() as f32;
    let mut out = Vec::new();
    for t in surface.triangles().iter().filter(|t| t.normal.y < -0.9) {
        let texel = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
        let lo = texel[0].min(texel[1]).min(texel[2]).floor();
        let hi = texel[0].max(texel[1]).max(texel[2]).ceil();
        for y in lo.y as u32..(hi.y as u32).min(image.size()) {
            for x in lo.x as u32..(hi.x as u32).min(image.size()) {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                if image.pixel(x, y)[3] < alpha.max(1) {
                    continue;
                }
                if let Some(w) = barycentric(p, texel)
                    && w.iter().all(|v| *v >= 0.0)
                {
                    let at = t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2];
                    out.push(Vec2::new(at.x, at.z));
                }
            }
        }
    }
    out
}

/// How many square centimetres of the front one texel covers.
fn texel_area(image: &Image) -> f32 {
    let mut full = Image::new(image.size()).unwrap();
    for y in 0..full.size() {
        for x in 0..full.size() {
            full.set_pixel(x, y, [255; 4]);
        }
    }
    100.0 * 100.0 / on_the_front(&full, 1).len() as f32
}

/// The radius of a circle as big as the paint on the front, and how round
/// it is: its longest spread over its shortest (1 for a circle).
fn size_and_shape(image: &Image) -> (f32, f32) {
    let list = on_the_front(image, 128);
    assert!(!list.is_empty(), "nothing painted at half strength");
    let n = list.len() as f32;
    let middle = list.iter().copied().sum::<Vec2>() / n;
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for p in &list {
        let d = *p - middle;
        xx += d.x * d.x / n;
        xy += d.x * d.y / n;
        yy += d.y * d.y / n;
    }
    let half = (xx + yy) / 2.0;
    let apart = ((xx - yy).powi(2) / 4.0 + xy * xy).sqrt();
    let radius = (n * texel_area(image) / std::f32::consts::PI).sqrt();
    (radius, ((half + apart) / (half - apart)).sqrt())
}

const MIDDLE: Vec3 = Vec3::new(0.0, -50.0, 50.0);

#[test]
fn a_wrapped_dab_is_the_same_from_every_angle() {
    let surface = cube();
    for size in [Size::Object(12.0), Size::Texture(48.0)] {
        let dab = |degrees: f32| {
            let view = seen_from(MIDDLE, degrees);
            let painter = Painter::new(&surface, view, brush(Alignment::Wrap), size);
            size_and_shape(&painter.one(MIDDLE))
        };
        let straight = dab(0.0);
        for degrees in [-80.0, -60.0, 20.0, 45.0, 65.0, 75.0, 80.0] {
            let (radius, shape) = dab(degrees);
            assert!(
                (radius / straight.0 - 1.0).abs() < 0.02 && shape < 1.03,
                "{size:?} from {degrees}: radius {radius} ({} straight on), {shape} round",
                straight.0
            );
        }
        if let Size::Object(r) = size {
            assert!((straight.0 / r - 1.0).abs() < 0.02);
        }
    }
}

/// `cargo test -p paint how_dabs_land -- --nocapture` prints the table.
#[test]
fn how_dabs_land_by_alignment_size_space_and_angle() {
    let surface = cube();
    println!("radius on the surface (cm) / longest over shortest / strength in the middle");
    println!(
        "{:>8} {:>9} {:>20} {:>20} {:>20} {:>20} {:>20}",
        "", "", "0", "45", "65", "78", "84"
    );
    for alignment in Alignment::SHOWN {
        for size in [
            Size::Viewport(50.0),
            Size::Object(10.0),
            Size::Texture(40.0),
        ] {
            let mut row = Vec::new();
            for degrees in [0.0, 45.0, 65.0, 78.0, 84.0] {
                let view = seen_from(MIDDLE, degrees);
                let painter = Painter::new(&surface, view, brush(alignment), size);
                let image = painter.one(MIDDLE);
                let most = (!on_the_front(&image, 1).is_empty())
                    .then(|| {
                        (0..=255u8)
                            .rev()
                            .find(|a| !on_the_front(&image, *a).is_empty())
                    })
                    .flatten()
                    .unwrap_or(0);
                // Its shape whatever its strength.
                let mut solid = image.clone();
                for y in 0..image.size() {
                    for x in 0..image.size() {
                        if image.pixel(x, y)[3] > most / 2 {
                            solid.set_pixel(x, y, [255; 4]);
                        }
                    }
                }
                let (radius, shape) = size_and_shape(&solid);
                row.push((radius, shape, f32::from(most) / 255.0));
            }
            let cells: Vec<String> = row
                .iter()
                .map(|(r, s, m)| format!("{r:>7.2} {s:>5.2} {:>4.0}%", m * 100.0))
                .collect();
            let name = match size {
                Size::Viewport(_) => "Viewport",
                Size::Object(_) => "Object",
                Size::Texture(_) => "Texture",
            };
            println!(
                "{:>8} {name:>9} {}",
                format!("{alignment:?}"),
                cells
                    .iter()
                    .map(|c| format!("{c:>20}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            );
            // Laid on the surface, round and as big from every angle; the
            // standard one at full strength too.
            if alignment != Alignment::Camera {
                for (radius, shape, _) in &row {
                    assert!(
                        (radius / row[0].0 - 1.0).abs() < 0.03,
                        "{alignment:?} {size:?}"
                    );
                    assert!(*shape < 1.04, "{alignment:?} {size:?}: {shape}");
                }
            }
            if alignment == Alignment::Wrap {
                assert!(row.iter().all(|r| r.2 > 0.99), "{size:?}: {row:?}");
            }
        }
    }
}

/// How wide a stroke along the front is at each centimetre of its middle
/// part, from `from` to `to` across.
fn widths(image: &Image, from: i32, to: i32) -> Vec<f32> {
    let list = on_the_front(image, 128);
    let texel = texel_area(image).sqrt();
    (from..to)
        .map(|x| {
            let up = list.iter().filter(|p| p.x.floor() as i32 == x).map(|p| p.y);
            let (lo, hi) = up.fold((f32::MAX, f32::MIN), |(l, h), y| (l.min(y), h.max(y)));
            hi - lo + texel
        })
        .collect()
}

#[test]
fn a_stroke_is_as_even_turned_far_away_as_straight_on() {
    let surface = cube();
    let (from, to) = (MIDDLE - Vec3::X * 35.0, MIDDLE + Vec3::X * 35.0);
    for alignment in [Alignment::Wrap, Alignment::Planar, Alignment::Uv] {
        let mut dabs = Vec::new();
        for degrees in [0.0, 45.0, 65.0, 75.0, 80.0] {
            let painter = Painter::new(
                &surface,
                seen_from(MIDDLE, degrees),
                brush(alignment),
                Size::Object(5.0),
            );
            let spots = painter.spots(from, to);
            // The same dabs, as far apart.
            let gaps = spots.windows(2).map(|p| p[0].world.distance(p[1].world));
            for gap in gaps {
                assert!(
                    (gap - 1.0).abs() < 0.03,
                    "{alignment:?} from {degrees}: {gap}"
                );
            }
            dabs.push(spots.len());
            if alignment != Alignment::Wrap {
                continue;
            }
            // From edge to edge at full strength, and no beads.
            let image = painter.paint(&spots);
            for (x, width) in widths(&image, -34, 34).into_iter().enumerate() {
                assert!(
                    (width - 10.0).abs() < 0.35,
                    "from {degrees}, at {x}: {width} wide"
                );
            }
        }
        let (least, most) = (dabs.iter().min().unwrap(), dabs.iter().max().unwrap());
        assert!(most - least <= 1, "{alignment:?}: {dabs:?}");
    }
}

/// How much of what `a` and `b` paint differs by more than a third.
fn differs(a: &Image, b: &Image) -> f32 {
    let (mut painted, mut off) = (0, 0);
    for y in 0..a.size() {
        for x in 0..a.size() {
            let (p, q) = (a.pixel(x, y)[3], b.pixel(x, y)[3]);
            painted += u32::from(p > 0 || q > 0);
            off += u32::from(p.abs_diff(q) > 85);
        }
    }
    off as f32 / painted.max(1) as f32
}

#[test]
fn tips_keep_their_look_and_follow_the_stroke_on_the_surface() {
    let surface = cube();
    // Slanting, so a way worked out on screen would be another way on the
    // surface.
    let (from, to) = (Vec3::new(-25.0, -50.0, 30.0), Vec3::new(25.0, -50.0, 70.0));
    for tip in Tip::ALL {
        let stroke = |degrees: f32| {
            let brush = Brush {
                tip,
                ..brush(Alignment::Wrap)
            };
            let view = seen_from(MIDDLE, degrees);
            Painter::new(&surface, view, brush, Size::Object(8.0)).stroke(from, to)
        };
        let straight = stroke(0.0);
        for degrees in [50.0, 70.0] {
            let turned = stroke(degrees);
            // Spatter's specks lie loose: where a dab lands a hair off,
            // so do they.
            let allowed = if tip == Tip::Spatter { 0.15 } else { 0.05 };
            let off = differs(&straight, &turned);
            assert!(off < allowed, "{tip:?} from {degrees}: {off} differs");
        }
    }
}

#[test]
fn a_stroke_painted_again_is_the_stroke() {
    let surface = cube();
    let (from, to) = (Vec3::new(-25.0, -50.0, 30.0), Vec3::new(44.0, -50.0, 70.0));
    let shape = crate::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    for alignment in [Alignment::Wrap, Alignment::Planar, Alignment::Uv] {
        for tip in Tip::ALL {
            let painter = Painter::new(
                &surface,
                seen_from(MIDDLE, 60.0),
                Brush {
                    tip,
                    ..brush(alignment)
                },
                Size::Object(8.0),
            );
            let spots = painter.spots(from, to);
            let record = StrokeRecord {
                kind: painter.brush.kind,
                color: painter.brush.color,
                hardness: painter.brush.hardness,
                flow: painter.brush.flow,
                through: false,
                dabs: spots
                    .iter()
                    .map(|s| DabRecord {
                        at: s.world,
                        toward: painter.view.toward_camera(s.world),
                        radius: 8.0,
                        strength: 1.0,
                        way: s.way,
                        mirrored: false,
                        lean: Vec2::ZERO,
                        sprout: crate::Sprout::None,
                    })
                    .collect(),
                fills: Vec::new(),
                figures: Vec::new(),
                tip,
                alignment,
                laying: Laying::Along,
                grain: 0.0,
                seed: 0,
                locked: false,
                form: Default::default(),
                picture: None,
                repeats: false,
            };
            let again = crate::resize::repaint(&[Arc::new(record)], 1024, &shape).unwrap();
            let off = differs(&painter.paint(&spots), &again);
            assert!(off < 0.01, "{alignment:?} {tip:?}: {off} differs");
        }
    }
}

#[test]
fn a_dab_on_one_finger_leaves_the_next_one_clean() {
    // Two upright bars 1 cm apart, each with half the texture.
    let bar = |by: f32, u: f32| {
        cube()
            .triangles()
            .iter()
            .map(|t| PaintTriangle {
                points: t.points.map(|p| Vec3::new(p.x * 0.1 + by, p.y * 0.1, p.z)),
                uvs: t.uvs.map(|uv| Vec2::new(uv.x * 0.5 + u, uv.y)),
                normal: t.normal,
                ..*t
            })
            .collect::<Vec<_>>()
    };
    let surface = PaintSurface::from_triangles([bar(-5.5, 0.0), bar(5.5, 0.5)].concat());
    let at = Vec3::new(-2.5, -5.0, 50.0);
    let count = |alignment| {
        let view = seen_from(at, 25.0);
        let image = Painter::new(&surface, view, brush(alignment), Size::Object(6.0)).one(at);
        let half = image.size() / 2;
        let on = |x: std::ops::Range<u32>| {
            x.map(|x| {
                (0..image.size())
                    .filter(|y| image.pixel(x, *y)[3] > 0)
                    .count()
            })
            .sum::<usize>()
        };
        (on(0..half), on(half..image.size()))
    };
    let (mine, next) = count(Alignment::Wrap);
    assert!(mine > 500 && next == 0, "{mine}, {next}");
    assert!(
        count(Alignment::Camera).1 > 0,
        "from the camera both take it"
    );
}

#[test]
fn every_part_of_a_ball_that_is_seen_takes_an_even_ring_of_paint() {
    // A big dab in the middle of a ball reaches as far every way, and the
    // paint thins out only right at its outline.
    let surface = PaintSurface::of(&PrimitiveKind::Sphere.standard().mesh());
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let view = seen_from(middle, 0.0);
    let painter = Painter::new(&surface, view, brush(Alignment::Wrap), Size::Object(60.0));
    let front = surface.hit(view.eye, view.forward).unwrap();
    let at = view.eye + view.forward * front.0;
    let image = painter.one(at);
    let size = image.size() as f32;
    let radius = (at - middle).length();
    let mut checked = 0;
    for t in surface.triangles() {
        let place = (t.points[0] + t.points[1] + t.points[2]) / 3.0;
        let uv = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
        let far = (place - middle).angle_between(at - middle) * radius;
        let x = ((uv.x * size) as u32).min(image.size() - 1);
        let y = (((1.0 - uv.y) * size) as u32).min(image.size() - 1);
        let alpha = image.pixel(x, y)[3];
        if far < 57.0 {
            assert_eq!(alpha, 255, "{far} along the ball");
            checked += 1;
        } else if far > 63.0 {
            assert_eq!(alpha, 0, "{far} along the ball");
        }
    }
    assert!(checked > 100);
}

#[test]
fn a_dab_beside_an_edge_paints_the_other_side_as_far_as_it_reaches() {
    // 6 from the right edge, 16 across: 10 onto the side, not further.
    let surface = cube();
    let at = Vec3::new(44.0, -50.0, 50.0);
    let view = seen_from(at, 40.0);
    let image = Painter::new(&surface, view, brush(Alignment::Wrap), Size::Object(16.0)).one(at);
    let side = texels_on(&image, [1, 0, 0]) as f32 * texel_area(&image);
    // What is left of a circle past a line 6 from its middle.
    let (r, d) = (16.0f32, 6.0f32);
    let past = r * r * (d / r).acos() - d * (r * r - d * d).sqrt();
    assert!((side / past - 1.0).abs() < 0.05, "{side} cm², not {past}");
}

#[test]
fn a_stroke_over_an_edge_leaves_no_line_along_it() {
    let surface = cube();
    let (from, to) = (Vec3::new(20.0, -50.0, 50.0), Vec3::new(50.0, -10.0, 50.0));
    for degrees in [18.0, 45.0, 72.0] {
        let view = seen_from(Vec3::new(50.0, -50.0, 50.0), degrees);
        let painter = Painter::new(&surface, view, brush(Alignment::Wrap), Size::Object(5.0));
        let image = painter.stroke(from, to);
        // Every texel of either side, right up to the edge and the one
        // past it, half the stroke's width up and down.
        let size = image.size() as f32;
        for t in surface.triangles() {
            for n in 0..400 {
                let z = 47.0 + 6.0 * (n % 20) as f32 / 20.0;
                let off = (n / 20) as f32 * 0.1;
                for p in [
                    Vec3::new(50.0 - off, -50.0, z),
                    Vec3::new(50.0, -50.0 + off, z),
                ] {
                    let Some((w, gap)) = on_triangle(&t.points, p) else {
                        continue;
                    };
                    if gap > 1e-3 || w.iter().any(|v| *v < -1e-4) {
                        continue;
                    }
                    let uv = t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
                    let (x, y) = ((uv.x * size) as u32, ((1.0 - uv.y) * size) as u32);
                    let alpha = image.pixel(x.min(1023), y.min(1023))[3];
                    assert_eq!(
                        alpha, 255,
                        "from {degrees}, at {p}, texel {x} {y}, faces {}",
                        t.normal
                    );
                }
            }
        }
    }
}

#[test]
fn old_strokes_are_laid_as_they_were() {
    // Straight through space, and fading on a side turned far away.
    let surface = cube();
    let view = seen_from(MIDDLE, 82.0);
    let painter = Painter::new(&surface, view, brush(Alignment::Wrap), Size::Object(10.0));
    let spot = painter.under(view.screen(MIDDLE).unwrap().0, 0.0).unwrap();
    let paint = |laying: Laying| {
        let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
        paint_dabs(
            &mut canvas,
            &[DabJob {
                target: Target {
                    surface: &surface,
                    slots: &[0],
                    model: Mat4::IDENTITY,
                    view: &view,
                    depth: None,
                },
                brush: painter.brush,
                dab: painter.dab(&spot, 0),
                laying,
            }],
        );
        let image = canvas.image().clone();
        (0..=255u8)
            .rev()
            .find(|a| !on_the_front(&image, *a).is_empty())
    };
    assert_eq!(paint(Laying::Along), Some(255));
    let old = f32::from(paint(Laying::Straight).unwrap()) / 255.0;
    let faded = 8.0f32.to_radians().sin() / 0.2;
    assert!((old - faded).abs() < 0.08, "{old}, as before {faded}");
}

/// An upright rectangle facing the front at `y`, `half` wide to each side
/// and 100 tall, on the part of the texture from `u` across.
fn board(y: f32, half: f32, u: f32) -> [PaintTriangle; 2] {
    let corner = |x: f32, z: f32| {
        (
            Vec3::new(x * half, y, z * 100.0),
            Vec2::new((x + 1.0) * 0.25 + u, z),
        )
    };
    let (a, b, c, d) = (
        corner(-1.0, 0.0),
        corner(1.0, 0.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    );
    let make = |t: [(Vec3, Vec2); 3]| PaintTriangle {
        points: t.map(|p| p.0),
        uvs: t.map(|p| p.1),
        normal: Vec3::NEG_Y,
        slot: 0,
        face: 0,
        corners: [0; 3],
    };
    [make([a, b, c]), make([a, c, d])]
}

/// A view as the app makes them: from `far` away, near 1 cm and far 5 km,
/// in perspective or flat.
fn as_the_app_sees(target: Vec3, far: f32, flat: bool) -> View {
    let eye = target + Vec3::NEG_Y * far;
    let look = look_at(eye, target, Vec3::Z);
    let high = far * HALF.tan();
    let projection = if flat {
        let deep = 1.0 / (1.0 - 500_000.0);
        Mat4::from_translation(Vec3::Z * deep)
            * Mat4::from_scale(Vec3::new(1.0 / high, 1.0 / high, deep))
    } else {
        perspective(HALF * 2.0, 1.0, 1.0, 500_000.0)
    };
    View {
        view_projection: projection * look,
        size: Vec2::splat(VIEW),
        eye,
        forward: Vec3::Y,
        flat,
    }
}

#[test]
fn a_part_behind_another_takes_nothing_however_far_the_camera_is() {
    // A strap 10 wide, 3 in front of a body.
    let (strap, body) = (board(-53.0, 5.0, 0.0), board(-50.0, 50.0, 0.5));
    let surface = PaintSurface::from_triangles([strap, body].concat());
    let at = Vec3::new(0.0, -53.0, 50.0);
    for far in [100.0, 400.0, 1150.0, 3000.0] {
        for flat in [false, true] {
            let view = as_the_app_sees(at, far, flat);
            let map = DepthMap::of(&surface, Mat4::IDENTITY, &view);
            let mut dab = sized_on(&view, at, 20.0);
            dab.radius = 20.0 / (far * HALF.tan() * 2.0 / VIEW);
            let mut canvas = StrokeCanvas::new(Image::new(512).unwrap());
            let target = Target {
                surface: &surface,
                slots: &[0],
                model: Mat4::IDENTITY,
                view: &view,
                depth: Some(&map),
            };
            paint_dab(&mut canvas, &target, &brush(Alignment::Camera), &dab);
            // Clear of the strap's edge by the map's few spots there.
            let clear = 5.0 - (far * HALF.tan() * 2.0 / VIEW * 2.5).max(1.0);
            // The body's texels by how far they lie from its middle line.
            let (mut hidden, mut seen, mut strap) = (0, 0, 0);
            for (x, y) in painted(canvas.image()) {
                let across = ((x as f32 + 0.5) / 512.0 - 0.75) * 200.0;
                let up = 100.0 - (y as f32 + 0.5) / 5.12;
                match across {
                    a if a < -50.0 => strap += 1,
                    a if a.abs() < clear && (up - 50.0).abs() < 15.0 => hidden += 1,
                    _ => seen += 1,
                }
            }
            assert!(
                strap > 100 && seen > 100,
                "{far}, flat {flat}: {strap}, {seen}"
            );
            assert_eq!(hidden, 0, "from {far}, flat {flat}");
        }
    }
}

/// How strongly the paint lies on a cylinder's side, half way up, by the
/// angle round it from the front, in degrees.
fn round_the_side(surface: &PaintSurface, image: &Image) -> Vec<(f32, u8)> {
    let size = image.size() as f32;
    let mut out: Vec<(f32, u8)> = (0..1000)
        .filter_map(|n| {
            let angle = n as f32 * 0.1;
            let (s, c) = angle.to_radians().sin_cos();
            let way = Vec3::new(s, -c, 0.0);
            let (d, i) = surface.hit(Vec3::Z * 50.0 + way * 900.0, -way)?;
            let t = &surface.triangles()[i];
            let ([a, b, c], _) = on_triangle(&t.points, Vec3::Z * 50.0 + way * (900.0 - d))?;
            let uv = t.uvs[0] * a + t.uvs[1] * b + t.uvs[2] * c;
            let (x, y) = ((uv.x * size) as u32, ((1.0 - uv.y) * size) as u32);
            Some((
                angle,
                image.pixel(x.min(image.size() - 1), y.min(image.size() - 1))[3],
            ))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

#[test]
fn paint_thins_evenly_near_the_outline_of_a_round_shape() {
    let surface = PaintSurface::of(&PrimitiveKind::Cylinder.standard().mesh());
    let target = Vec3::new(0.0, 0.0, 50.0);
    let view = seen_from(target, 0.0);
    // The outline as the camera sees it, short of a quarter turn.
    let outline = 90.0 - (50.0f32 / 400.0).asin().to_degrees();
    for alignment in Alignment::ALL {
        let painter = Painter::new(&surface, view, brush(alignment), Size::Object(12.0));
        let line = (Vec3::new(0.0, -50.0, 50.0), Vec3::new(49.4, 0.0, 50.0));
        let side = round_the_side(&surface, &painter.stroke(line.0, line.1));
        // No step from one polygon to the next: over a degree (a texel or
        // two) the strength changes a little only.
        for pair in side.windows(11) {
            let (a, b) = (pair[0], pair[10]);
            if b.0 < outline - 6.0 {
                assert!(
                    a.1.abs_diff(b.1) < 60,
                    "{alignment:?}: {} to {} at {}\u{b0}",
                    a.1,
                    b.1,
                    a.0
                );
            }
        }
        if alignment != Alignment::Camera {
            let full = side.iter().filter(|s| s.1 > 250).map(|s| s.0);
            let last = full.fold(0.0, f32::max);
            assert!(
                last > outline - 9.0,
                "{alignment:?}: full to {last} of {outline}"
            );
        }
    }
}

#[test]
fn a_flat_dab_beside_a_bevel_lies_on_the_face_it_landed_on() {
    // A wide face and a narrow slanting one beside it, 8 from the middle
    // of the dab.
    let wide = board(-50.0, 50.0, 0.0);
    let slant = wide.map(|t| PaintTriangle {
        points: t.points.map(|p| {
            let along = (p.x + 50.0) / 100.0 * 4.0;
            Vec3::new(50.0 + along, -50.0 + along, p.z)
        }),
        uvs: t.uvs.map(|uv| uv + Vec2::X * 0.5),
        normal: Vec3::new(1.0, -1.0, 0.0).normalize(),
        ..t
    });
    let surface = PaintSurface::from_triangles([wide, slant].concat());
    let at = Vec3::new(42.0, -50.0, 50.0);
    let image = Painter::new(
        &surface,
        seen_from(at, 0.0),
        brush(Alignment::Planar),
        Size::Object(12.0),
    )
    .one(at);
    let on_face: Vec<u8> = painted(&image)
        .into_iter()
        .filter(|(x, _)| *x < image.size() / 2)
        .map(|(x, y)| image.pixel(x, y)[3])
        .collect();
    assert!(on_face.len() > 1000);
    assert!(on_face.iter().all(|a| *a == 255), "full strength all over");
}

#[test]
fn the_rim_paints_a_shape_the_brushs_middle_is_beside() {
    let surface = cube();
    // 4 beside the front's right edge, seen from in front; and the same
    // seen slanting from the left, past the edge.
    for degrees in [0.0, -50.0] {
        let view = seen_from(MIDDLE, degrees);
        let painter = Painter::new(&surface, view, brush(Alignment::Wrap), Size::Object(12.0));
        let out = Vec3::new(54.0, -50.0, 50.0);
        let (screen, _) = view.screen(out).unwrap();
        assert!(painter.under(screen, 0.0).is_none(), "off the shape");
        let edge = Vec3::new(50.0, -50.0, 50.0);
        let points = view.screen(edge).unwrap().0.distance(screen);
        let way = (view.unproject(screen, 0.5).unwrap() - view.eye).normalize();
        let world = crate::wrap::beside(
            (view.eye, way),
            (edge, Vec3::NEG_Y),
            points,
            painter.point(edge),
        );
        assert!(world.distance(out) < 0.1, "{world}");
        let image = painter.paint(&[Spot {
            screen,
            along: 0.0,
            world,
            triangle: 0,
            gap: 1.0,
            way: Vec3::ZERO,
        }]);
        // The part of a circle past a line 4 from its middle, on the front
        // only.
        let (r, d) = (12.0f32, 4.0f32);
        let part = r * r * (d / r).acos() - d * (r * r - d * d).sqrt();
        let front = on_the_front(&image, 128).len() as f32 * texel_area(&image);
        assert!(
            (front / part - 1.0).abs() < 0.05,
            "{degrees}: {front}, not {part}"
        );
        assert_eq!(texels_on(&image, [1, 0, 0]), 0);
    }
    // Where the edge is seen almost edge-on, not off for ever.
    let far = crate::wrap::beside(
        (Vec3::NEG_Y * 400.0, Vec3::Y),
        (Vec3::X * 50.0, Vec3::new(1.0, -0.001, 0.0).normalize()),
        10.0,
        0.2,
    );
    assert!(
        far.is_finite() && far.distance(Vec3::X * 50.0) <= 6.01,
        "{far}"
    );
}

/// A bumpy ball of about 80 000 polygons, 100 cm across, standing on the
/// ground, its texture wrapped round it.
fn dense_ball() -> PaintSurface {
    let ball = PaintSurface::of(&mesh::samples::heavy_ball(80_000, 50.0));
    let triangles = ball.triangles().iter().map(|t| {
        let middle = (t.points[0] + t.points[1] + t.points[2]) / 3.0;
        // From behind round to behind, so the front is whole.
        let round = |p: Vec3| p.x.atan2(-p.y) / std::f32::consts::TAU + 0.5;
        let uvs = t.points.map(|p| {
            let mut u = round(p);
            // A triangle over the join stays on the side its middle is.
            u += (round(middle) - u).round();
            let up = ((p.z - 50.0) / 52.5).clamp(-1.0, 1.0).asin();
            Vec2::new(u, up / std::f32::consts::PI + 0.5)
        });
        PaintTriangle { uvs, ..*t }
    });
    PaintSurface::from_triangles(triangles.collect())
}

/// What one quick move of the mouse across nearly the whole view costs on
/// a wide wall turned far away: `cargo test --release -p paint
/// a_big_jump_speed -- --ignored --nocapture`.
#[test]
#[ignore = "a timing, run by hand"]
fn a_big_jump_speed() {
    let wall = PaintSurface::from_triangles(board(-50.0, 2000.0, 0.0).to_vec());
    for degrees in [0.0, 60.0, 80.0] {
        let view = seen_from(MIDDLE, degrees);
        for points in [5.0, 20.0, 60.0] {
            let mut painter =
                Painter::new(&wall, view, brush(Alignment::Wrap), Size::Viewport(points));
            painter.texture = 4096;
            let start = std::time::Instant::now();
            let mut find = |s: Vec2, t: f32| painter.under(s, t);
            let line = (Vec2::new(150.0, 400.0), Vec2::new(750.0, 400.0));
            let spots = Trail::default().go(line, &mut find, &in_the_world);
            let found = start.elapsed();
            painter.paint(&spots);
            println!(
                "{degrees}\u{b0} {points} pt: {} dabs, found in {:.1} ms, {:.1} ms in all",
                spots.len(),
                found.as_secs_f64() * 1000.0,
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
    }
}

/// How long strokes take: `cargo test --release -p paint stroke_speed --
/// --ignored --nocapture`.
#[test]
#[ignore = "a timing, run by hand"]
fn stroke_speed() {
    let shapes = [
        ("box, 12 triangles", cube(), Vec3::ZERO),
        ("ball, 80 000 polygons", dense_ball(), Vec3::ZERO),
    ];
    for (name, surface, by) in &shapes {
        surface.links();
        for texture in [2048, 4096] {
            for alignment in [Alignment::Camera, Alignment::Wrap] {
                for degrees in [0.0, 78.0] {
                    for points in [12.0, 60.0] {
                        let middle = MIDDLE + *by;
                        let view = seen_from(middle, degrees);
                        let mut painter =
                            Painter::new(surface, view, brush(alignment), Size::Viewport(points));
                        painter.texture = texture;
                        let mut times = Vec::new();
                        let mut dabs = 0;
                        for _ in 0..3 {
                            let start = std::time::Instant::now();
                            let spots =
                                painter.spots(middle - Vec3::X * 30.0, middle + Vec3::X * 30.0);
                            painter.paint(&spots);
                            dabs = spots.len();
                            times.push(start.elapsed().as_secs_f64() * 1000.0);
                        }
                        times.sort_by(f64::total_cmp);
                        println!(
                            "{name:<22} {texture} {:<7} {degrees:>3}° {points:>3} pt: {dabs:>4} dabs, {:.0} to {:.0} ms",
                            format!("{alignment:?}"),
                            times[0],
                            times[2]
                        );
                    }
                }
            }
        }
    }
}
