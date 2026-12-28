//! Moving paint tile by tile gives exactly what moving it triangle by
//! triangle, each texel looked up on its own, gave: the older way is kept
//! here to compare with.

use super::*;
use crate::surface::barycentric;
use crate::{Layer, Mask};
use mesh::Mesh;

/// `follow` as it was until decision 0330 (its triangles in the order of
/// the shape, where it took them in any order).
fn texel_by_texel(
    set: &TextureSet,
    before: &[Shape<'_>],
    after: &[Shape<'_>],
) -> Option<TextureSet> {
    let size = set.size as f32;
    let mut out = set.clone();
    let old = images(&set.layers);
    let cover = covered_by(before, set.size);
    let mut moved = false;
    let mut new = images_mut(&mut out.layers);
    for shape in after {
        let Some(was) = before.iter().find(|b| b.id == shape.id) else {
            continue;
        };
        let (old_faces, now_faces) = (by_face(was), by_face(shape));
        for (i, t) in shape.surface.triangles().iter().enumerate() {
            if !shape.slots.contains(&t.slot) {
                continue;
            }
            let now = &now_faces[&t.face];
            let k = now.iter().position(|n| *n == i).unwrap();
            let same = old_faces
                .get(&t.face)
                .filter(|o| o.len() == now.len())
                .map(|o| &was.surface.triangles()[o[k]])
                .filter(|o| o.corners == t.corners);
            if same.is_some_and(|o| o.uvs == t.uvs) {
                continue;
            }
            moved |= move_triangle((&old, cover.as_ref()), &mut new, size, t, same, was);
        }
    }
    drop(new);
    moved.then_some(out)
}

/// Fills the texels of triangle `t` in every image of `new` from where
/// they were in `old`: from `same` (the same triangle before) point for
/// point, or else from the nearest place on `was`. Whether any texel was
/// filled.
fn move_triangle(
    (old, cover): (&[&Image], Option<&Coverage>),
    new: &mut [&mut Image],
    size: f32,
    t: &PaintTriangle,
    same: Option<&PaintTriangle>,
    was: &Shape<'_>,
) -> bool {
    let texel = t.uvs.map(|uv| Vec2::new(uv.x * size, (1.0 - uv.y) * size));
    let lo = (texel[0].min(texel[1]).min(texel[2]) - Vec2::splat(EDGE_REACH)).max(Vec2::ZERO);
    let hi = (texel[0].max(texel[1]).max(texel[2]) + Vec2::splat(EDGE_REACH))
        .min(Vec2::splat(size - 1.0));
    if lo.x > hi.x || lo.y > hi.y || !lo.is_finite() || !hi.is_finite() {
        return false;
    }
    let edges = edge_lines(&texel);
    // Where a place in this triangle (in texels) was on the old texture
    // (in texels, middles at whole numbers).
    let from = |p: Vec2| -> Option<Place> {
        let w = clamp_weights(barycentric(p, texel)?);
        Some(match same {
            Some(o) => Place::on(&o.uvs, w, size),
            None => {
                let at: Vec3 = t.points[0] * w[0] + t.points[1] * w[1] + t.points[2] * w[2];
                let (i, v) = was.surface.closest(at, was.slots)?;
                Place::on(&was.surface.triangles()[i].uvs, v, size)
            }
        })
    };
    // A polygon made smaller on the texture (packed tighter) covers more
    // old texels with each new one: those are averaged over, a few
    // samples across each way, rather than one picked.
    let across = same.map_or(1, |o| {
        let area = |uvs: &[Vec2; 3]| ((uvs[1] - uvs[0]).perp_dot(uvs[2] - uvs[0])).abs();
        let shrink = (area(&o.uvs) / area(&t.uvs).max(1e-12)).sqrt();
        if shrink.is_finite() {
            (shrink.ceil() as usize).clamp(1, MAX_SAMPLES_ACROSS)
        } else {
            1
        }
    });
    let mut any = false;
    for y in lo.y.floor() as u32..=hi.y.ceil() as u32 {
        for x in lo.x.floor() as u32..=hi.x.ceil() as u32 {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            if !edges
                .iter()
                .all(|(on, inside)| (p - *on).dot(*inside) >= -EDGE_REACH)
            {
                continue;
            }
            let mut places =
                [Place::inside(Vec2::ZERO, 16); MAX_SAMPLES_ACROSS * MAX_SAMPLES_ACROSS];
            let mut count = 0;
            let step = 1.0 / across as f32;
            for k in 0..across * across {
                let sub = if across == 1 {
                    p
                } else {
                    Vec2::new(
                        x as f32 + ((k % across) as f32 + 0.5) * step,
                        y as f32 + ((k / across) as f32 + 0.5) * step,
                    )
                };
                if let Some(at) = from(sub) {
                    places[count] = at;
                    count += 1;
                }
            }
            if count == 0 {
                continue;
            }
            let places = &places[..count];
            for (old, new) in old.iter().zip(new.iter_mut()) {
                let colour = average(places.iter().map(|at| sample(old, at, cover)));
                if new.pixel(x, y) != colour {
                    new.set_pixel(x, y, colour);
                }
            }
            any = true;
        }
    }
    any
}

/// A set with everything that moves in it: paint, a mask, a layer in a
/// group, a roughness of its own, and an empty layer. Every texel its own
/// colour, some see-through, so any difference shows.
fn busy_set(size: u32) -> TextureSet {
    let noise = |salt: u32| {
        let mut image = Image::new(size).unwrap();
        for y in 0..size {
            for x in 0..size {
                let n = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663) ^ salt)
                    .wrapping_mul(2_654_435_761);
                if !n.is_multiple_of(7) {
                    image.set_pixel(x, y, n.to_le_bytes());
                }
            }
        }
        image
    };
    let mut set = TextureSet::new(size).unwrap();
    let mut layer = Layer::paint("Paint", noise(1));
    layer.mask = Some(Mask {
        image: noise(2),
        white: true,
        inverted: false,
        strokes: Vec::new(),
        smart: None,
        touch: None,
    });
    layer.channels.roughness = Some(crate::ChannelPart::Paint(noise(3)));
    set.layers.push(layer);
    let inside = Layer::paint("Inside", noise(4));
    let mut group = Layer::paint("Group", Image::new(size).unwrap());
    group.content = Content::Group(vec![inside]);
    set.layers.push(group);
    set.layers
        .push(Layer::paint("Empty", Image::new(size).unwrap()));
    set
}

fn ball(sides: u32, rings: u32) -> Mesh {
    let params = mesh::primitives::SphereParams {
        radius: 60.0,
        sides,
        rings,
    };
    mesh::Primitive::Sphere(params).mesh()
}

/// `mesh` with its UVs turned and moved a little.
fn uvs_moved(mesh: &Mesh) -> Mesh {
    let mut out = mesh.clone();
    let count = mesh.face_layout().1.len();
    let uvs = mesh::uvs::Uvs::of(mesh).unwrap().into_values(count);
    let turn =
        glam::Affine2::from_scale_angle_translation(Vec2::splat(0.6), 0.3, Vec2::new(0.3, 0.05));
    assert!(mesh::uvs::set_uvs(
        &mut out,
        uvs.into_iter()
            .map(|uv| turn.transform_point2(uv))
            .collect(),
    ));
    out
}

/// The changes tried: the shape before and after.
fn changes() -> Vec<(&'static str, Mesh, Mesh)> {
    let coarse = ball(16, 8);
    let finer = mesh::subdivide::subdivide(&coarse, 2, true).unwrap();
    let mut dented = coarse.clone();
    let faces: Vec<_> = coarse.faces().map(|(f, _)| f).skip(20).take(9).collect();
    mesh::extrude::extrude_polygons(&mut dented, &faces, 12.0, Default::default());
    vec![
        (
            "UVs moved and made smaller",
            coarse.clone(),
            uvs_moved(&coarse),
        ),
        ("subdivided", coarse.clone(), finer.clone()),
        ("made coarser", finer, coarse.clone()),
        ("a few polygons pulled out", coarse, dented),
    ]
}

#[test]
fn every_texel_comes_out_as_when_each_was_looked_up_alone() {
    let set = busy_set(256);
    for (what, before, after) in changes() {
        let (before, after) = (PaintSurface::of(&before), PaintSurface::of(&after));
        let shape = |surface| Shape {
            id: 1,
            surface,
            slots: &[0],
        };
        let was = texel_by_texel(&set, &[shape(&before)], &[shape(&after)]);
        assert!(was.is_some(), "{what}: something moves");
        for cores in [1, 3] {
            let now = mesh::parallel::with_cores(cores, || {
                follow(&set, &[shape(&before)], &[shape(&after)])
            });
            assert!(now == was, "{what}, on {cores} cores");
        }
    }
}

#[test]
fn moving_says_how_far_it_is_and_stops() {
    let set = busy_set(256);
    let (_, before, after) = changes().remove(1);
    let (before, after) = (PaintSurface::of(&before), PaintSurface::of(&after));
    let shape = |surface| Shape {
        id: 1,
        surface,
        slots: &[0],
    };
    let watch = Arc::new(mesh::watch::Watch::default());
    mesh::watch::watched(&watch, || {
        mesh::watch::stage("moving", 0.0, 1.0);
        assert!(follow(&set, &[shape(&before)], &[shape(&after)]).is_some());
        assert_eq!(watch.share(), 1.0);
        watch.stop();
        assert!(follow(&set, &[shape(&before)], &[shape(&after)]).is_none());
    });
}

#[test]
fn points_looked_up_together_find_what_each_finds_alone() {
    let (_, before, _) = changes().remove(2);
    let surface = PaintSurface::of(&before);
    let mut found = Vec::new();
    // Near the shape, inside it, far from it, spread wide, and broken.
    for (centre, spread) in [
        (Vec3::new(60.0, 0.0, 60.0), 2.0),
        (Vec3::new(0.0, 0.0, 60.0), 5.0),
        (Vec3::new(500.0, -300.0, 900.0), 10.0),
        (Vec3::new(10.0, 20.0, 30.0), 150.0),
        (Vec3::new(f32::NAN, 0.0, 0.0), 1.0),
        (Vec3::new(5.0, 5.0, 5.0), 0.0),
    ] {
        let points: Vec<Vec3> = (0..64u32)
            .map(|i| {
                let n = |k: u32| (i.wrapping_mul(2_654_435_761).rotate_left(k * 9) % 1000) as f32;
                centre + (Vec3::new(n(0), n(1), n(2)) / 500.0 - Vec3::ONE) * spread
            })
            .collect();
        for slots in [&[0][..], &[7]] {
            surface.closest_to_each(&points, slots, &mut found);
            let alone: Vec<_> = points.iter().map(|p| surface.closest(*p, slots)).collect();
            assert_eq!(found, alone, "round {centre}, {spread} apart");
        }
    }
    surface.closest_to_each(&[], &[0], &mut found);
    assert!(found.is_empty());
}

/// How long moving the paint of the reviewer's shapes takes, the older
/// way and now. Run by hand in a release build:
/// `cargo test --release -p paint --lib how_long -- --ignored --nocapture`.
#[test]
#[ignore = "timing, by hand"]
fn how_long_moving_takes() {
    for (sides, rings, size, old_too) in [
        (48, 24, 2048, true),
        (48, 24, 4096, true),
        (192, 96, 4096, false),
    ] {
        let before = ball(sides, rings);
        let finer = mesh::subdivide::subdivide(&before, 2, true).unwrap();
        let mut set = TextureSet::new(size).unwrap();
        let mut image = Image::new(size).unwrap();
        for index in 0..image.tile_count() {
            image.set_tile(index, Some(Arc::new(vec![(index % 251) as u8; TILE_BYTES])));
        }
        set.layers.push(Layer::paint("Paint", image));
        for (what, after) in [("moved UVs", uvs_moved(&before)), ("subdivided", finer)] {
            let (before, after) = (PaintSurface::of(&before), PaintSurface::of(&after));
            let shape = |surface| Shape {
                id: 1,
                surface,
                slots: &[0],
            };
            let start = std::time::Instant::now();
            let now = follow(&set, &[shape(&before)], &[shape(&after)]);
            let quick = start.elapsed().as_secs_f32();
            let slow = old_too.then(|| {
                let start = std::time::Instant::now();
                let was = texel_by_texel(&set, &[shape(&before)], &[shape(&after)]);
                assert!(was == now, "{what}");
                start.elapsed().as_secs_f32()
            });
            println!(
                "{} polygons, {size} px, {what}: {quick:.2} s now, {slow:.2?} s before",
                sides * rings
            );
        }
    }
}
