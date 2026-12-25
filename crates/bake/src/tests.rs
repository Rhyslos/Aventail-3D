//! Tests for the baker.

use super::*;
use mesh::PrimitiveKind;

fn cube() -> PaintSurface {
    PaintSurface::of(&PrimitiveKind::Cube.standard().mesh())
}

fn source(surface: &PaintSurface) -> Source<'_> {
    Source {
        surface,
        slots: &[0],
        size: 128,
    }
}

/// The colour baked where the cube's surface nearest `at` lies.
fn at(image: &Image, surface: &PaintSurface, at: Vec3) -> [u8; 4] {
    let (i, w) = surface.closest(at, &[0]).unwrap();
    let t = &surface.triangles()[i];
    let uv = t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
    let size = image.size() as f32;
    image.pixel((uv.x * size) as u32, ((1.0 - uv.y) * size) as u32)
}

#[test]
fn position_and_normals_say_where_and_which_way() {
    let s = cube();
    let settings = BakeSettings::default();
    let position = bake(&[source(&s)], BakeKind::Position, &settings).unwrap();
    // The front's middle: half across, at the front (Y least), half up.
    let p = at(&position, &s, Vec3::new(0.0, -50.0, 50.0));
    assert!(
        (p[0] as i32 - 128).abs() < 8 && p[1] < 8 && (p[2] as i32 - 128).abs() < 8,
        "{p:?}"
    );
    let normals = bake(&[source(&s)], BakeKind::Normal, &settings).unwrap();
    let top = at(&normals, &s, Vec3::new(0.0, 0.0, 100.0));
    assert!(
        top[2] > 250 && (top[0] as i32 - 128).abs() < 3,
        "up: {top:?}"
    );
}

#[test]
fn occlusion_is_open_on_a_lone_cube_and_dark_in_a_corner() {
    let s = cube();
    let settings = BakeSettings {
        rays: 16,
        ..BakeSettings::default()
    };
    let open = bake(&[source(&s)], BakeKind::Occlusion, &settings).unwrap();
    let front = at(&open, &s, Vec3::new(0.0, -50.0, 50.0));
    assert!(front[0] > 250, "nothing blocks a lone cube: {front:?}");
    // Two boxes in steps: where the higher one's side meets the lower
    // one's top, it is darker than the outside.
    // Each in its own half of the texture.
    let half = |dx: f32| {
        let mut m = PrimitiveKind::Cube.standard().mesh();
        let faces: Vec<_> = m.faces().map(|(f, _)| f).collect();
        let squeeze = glam::Affine2::from_translation(glam::Vec2::new(dx, 0.0))
            * glam::Affine2::from_scale(glam::Vec2::splat(0.5));
        mesh::uvs::transform_uvs(&mut m, &faces, &[], squeeze);
        m
    };
    let mut l = half(0.0);
    let other = half(0.5);
    mesh::parts::append(
        &mut l,
        &other,
        glam::Mat4::from_translation(Vec3::new(100.0, 0.0, -50.0)),
    );
    let s = PaintSurface::of(&l);
    let settings = BakeSettings {
        rays: 32,
        reach: 0.5,
        ..BakeSettings::default()
    };
    let shaded = bake(&[source(&s)], BakeKind::Occlusion, &settings).unwrap();
    let corner = at(&shaded, &s, Vec3::new(49.0, 0.0, 53.0));
    let outside = at(&shaded, &s, Vec3::new(-50.0, 0.0, 50.0));
    assert!(
        i32::from(corner[0]) + 40 < i32::from(outside[0]),
        "corner {corner:?}, outside {outside:?}"
    );
}

#[test]
fn curvature_lights_outer_edges_and_leaves_faces_grey() {
    let s = cube();
    let settings = BakeSettings {
        edge_width: 0.05,
        ..BakeSettings::default()
    };
    let curvature = bake(&[source(&s)], BakeKind::Curvature, &settings).unwrap();
    let middle = at(&curvature, &s, Vec3::new(0.0, -50.0, 50.0));
    assert!((middle[0] as i32 - 128).abs() < 4, "flat: {middle:?}");
    let edge = at(&curvature, &s, Vec3::new(0.0, -50.0, 99.5));
    assert!(edge[0] > 200, "an outer edge: {edge:?}");
}

#[test]
fn ids_and_thickness() {
    let s = cube();
    let settings = BakeSettings {
        rays: 8,
        ..BakeSettings::default()
    };
    let ids = bake(&[source(&s)], BakeKind::Id, &settings).unwrap();
    assert_eq!(at(&ids, &s, Vec3::new(0.0, -50.0, 50.0)), id_colour(0));
    assert_ne!(id_colour(0), id_colour(1));
    // A thin slab is thinner than a cube.
    let thick = bake(&[source(&s)], BakeKind::Thickness, &settings).unwrap();
    let mut slab = mesh::Mesh::new();
    mesh::parts::append(
        &mut slab,
        &PrimitiveKind::Cube.standard().mesh(),
        glam::Mat4::from_scale(Vec3::new(1.0, 0.05, 1.0)),
    );
    let thin_surface = PaintSurface::of(&slab);
    let thin = bake(&[source(&thin_surface)], BakeKind::Thickness, &settings).unwrap();
    let a = at(&thick, &s, Vec3::new(0.0, -50.0, 50.0))[0];
    let b = at(&thin, &thin_surface, Vec3::new(0.0, -2.5, 50.0))[0];
    assert!(b > a + 60, "thin {b}, thick {a}");
}

#[test]
fn uncovered_texels_stay_empty_and_rays_hit_what_is_there() {
    let s = cube();
    let ids = bake(&[source(&s)], BakeKind::Id, &BakeSettings::default()).unwrap();
    assert_eq!(ids.pixel(0, 0)[3], 0, "outside every piece");
    let rays = Rays::of(&s);
    let d = rays
        .hit(Vec3::new(0.0, -200.0, 50.0), Vec3::Y, 1000.0)
        .unwrap();
    assert!((d - 150.0).abs() < 1e-3, "{d}");
    assert!(
        rays.hit(Vec3::new(0.0, -200.0, 50.0), Vec3::NEG_Y, 1000.0)
            .is_none()
    );
    assert!(
        rays.hit(Vec3::new(0.0, -200.0, 50.0), Vec3::Y, 100.0)
            .is_none()
    );
    // An empty shape: nothing to hit, nothing baked.
    let empty = PaintSurface::default();
    assert!(Rays::of(&empty).hit(Vec3::ZERO, Vec3::X, 10.0).is_none());
    let none = bake(
        &[Source {
            surface: &empty,
            slots: &[0],
            size: 64,
        }],
        BakeKind::Occlusion,
        &BakeSettings::default(),
    )
    .unwrap();
    assert!(none.is_empty());
}

#[test]
fn a_gradient_runs_up_the_shape() {
    let s = cube();
    let g = paint::Gradient {
        from: [0, 0, 0, 255],
        to: [255, 255, 255, 255],
        ..paint::Gradient::default()
    };
    let image = gradient(&[source(&s)], &g).unwrap();
    let low = at(&image, &s, Vec3::new(0.0, -50.0, 5.0))[0];
    let middle = at(&image, &s, Vec3::new(0.0, -50.0, 50.0))[0];
    let high = at(&image, &s, Vec3::new(0.0, -50.0, 95.0))[0];
    assert!(
        low < 30 && (110..150).contains(&middle) && high > 225,
        "{low} {middle} {high}"
    );
    // The top is all the high colour, the bottom all the low.
    assert_eq!(at(&image, &s, Vec3::new(0.0, 0.0, 100.0)), [255; 4]);
    assert_eq!(at(&image, &s, Vec3::new(0.0, 0.0, 0.0)), [0, 0, 0, 255]);
    // Along X instead: left dark, right light.
    let across = paint::Gradient {
        axis: paint::GradientAxis::X,
        ..g
    };
    let image = gradient(&[source(&s)], &across).unwrap();
    assert!(
        at(&image, &s, Vec3::new(-45.0, -50.0, 50.0))[0]
            < at(&image, &s, Vec3::new(45.0, -50.0, 50.0))[0]
    );
}

/// How much of a smart mask shows where the cube's surface nearest `p` is.
fn shown(image: &Image, s: &PaintSurface, p: Vec3) -> u8 {
    at(image, s, p)[0]
}

#[test]
fn smart_masks_pick_out_edges_faces_up_and_heights() {
    let s = cube();
    let quiet = |kind| paint::SmartMask {
        noise: 0.0,
        ..paint::SmartMask::of(kind)
    };
    let edges = smart_mask(&[source(&s)], &quiet(paint::SmartKind::Edges)).unwrap();
    assert!(
        shown(&edges, &s, Vec3::new(0.0, -50.0, 99.5)) > 200,
        "on the edge"
    );
    assert!(
        shown(&edges, &s, Vec3::new(0.0, -50.0, 50.0)) < 30,
        "the middle of a side"
    );
    // A cube has no inner edges.
    let cavities = smart_mask(&[source(&s)], &quiet(paint::SmartKind::Cavities)).unwrap();
    assert!(shown(&cavities, &s, Vec3::new(0.0, -50.0, 99.5)) < 30);
    let up = smart_mask(&[source(&s)], &quiet(paint::SmartKind::FacingUp)).unwrap();
    assert!(shown(&up, &s, Vec3::new(0.0, 0.0, 100.0)) > 225, "the top");
    assert!(shown(&up, &s, Vec3::new(0.0, -50.0, 50.0)) < 30, "a side");
    let height = smart_mask(&[source(&s)], &quiet(paint::SmartKind::Height)).unwrap();
    assert!(
        shown(&height, &s, Vec3::new(0.0, -50.0, 90.0)) > 225,
        "high"
    );
    assert!(shown(&height, &s, Vec3::new(0.0, -50.0, 10.0)) < 30, "low");
    // Noise breaks the border up: along the height's border, a mix.
    let noisy = paint::SmartMask {
        noise: 1.0,
        noise_size: 0.05,
        ..quiet(paint::SmartKind::Height)
    };
    let image = smart_mask(&[source(&s)], &noisy).unwrap();
    let values: Vec<u8> = (0..20)
        .map(|i| shown(&image, &s, Vec3::new(-45.0 + i as f32 * 4.5, -50.0, 50.0)))
        .collect();
    assert!(
        values.iter().any(|v| *v > 200) && values.iter().any(|v| *v < 55),
        "{values:?}"
    );
    // Another seed, another pattern.
    let other = smart_mask(&[source(&s)], &paint::SmartMask { seed: 2, ..noisy }).unwrap();
    assert_ne!(image, other);
}

#[test]
fn realism_masks_wear_edges_dirty_the_bottom_and_rust_down_the_sides() {
    let s = cube();
    let mask = |kind| smart_mask(&[source(&s)], &paint::SmartMask::of(kind)).unwrap();
    // How much shows, on average, along a line across a side at `z`.
    let along = |image: &Image, z: f32| -> f32 {
        (0..20)
            .map(|i| {
                f32::from(shown(
                    image,
                    &s,
                    Vec3::new(-45.0 + i as f32 * 4.5, -50.0, z),
                ))
            })
            .sum::<f32>()
            / 20.0
    };
    // Wear: on the top edge, broken up (some chipped, some not); little
    // in the middle of a side.
    let wear = mask(paint::SmartKind::Wear);
    let edge: Vec<u8> = (0..20)
        .map(|i| shown(&wear, &s, Vec3::new(-45.0 + i as f32 * 4.5, -50.0, 99.5)))
        .collect();
    assert!(edge.iter().any(|v| *v > 150), "chips show: {edge:?}");
    assert!(along(&wear, 99.5) > along(&wear, 50.0) + 40.0);
    // Dirt: more at the bottom than the top.
    let dirt = mask(paint::SmartKind::Dirt);
    assert!(along(&dirt, 5.0) > along(&dirt, 95.0) + 60.0);
    // Rust: shows somewhere on the sides, and differs from wear.
    let rust = mask(paint::SmartKind::Rust);
    assert!(along(&rust, 99.5) > 20.0);
    assert_ne!(rust, wear);
    // Each takes its seed.
    let other = smart_mask(
        &[source(&s)],
        &paint::SmartMask {
            seed: 5,
            ..paint::SmartMask::of(paint::SmartKind::Rust)
        },
    )
    .unwrap();
    assert_ne!(rust, other);
}

#[test]
fn a_material_layer_is_made_on_every_side_with_its_channels() {
    let s = cube();
    for kind in paint::MaterialKind::ALL {
        let fill = paint::MaterialFill::of(kind);
        let made = material(&[source(&s)], &fill).unwrap();
        for p in [
            Vec3::new(0.0, -50.0, 50.0),
            Vec3::new(50.0, 0.0, 50.0),
            Vec3::new(0.0, 0.0, 100.0),
        ] {
            let c = at(&made.colour, &s, p);
            assert_eq!(c[3], 255, "{kind:?} at {p}");
            // Between its two colours.
            for k in 0..3 {
                let (lo, hi) = (
                    fill.colour[k].min(fill.second[k]),
                    fill.colour[k].max(fill.second[k]),
                );
                assert!(
                    c[k] >= lo.saturating_sub(1) && c[k] <= hi + 1,
                    "{kind:?} {c:?}"
                );
            }
            let r = f32::from(at(&made.roughness, &s, p)[0]) / 255.0;
            assert!((r - fill.roughness).abs() <= 0.08, "{kind:?} roughness {r}");
            assert_eq!(
                at(&made.metal, &s, p)[0],
                (fill.metal * 255.0).round() as u8
            );
        }
    }
    // The pattern varies across a side, and with the seed.
    let wood = material(
        &[source(&s)],
        &paint::MaterialFill::of(paint::MaterialKind::Wood),
    )
    .unwrap();
    let values: std::collections::BTreeSet<u8> = (0..20)
        .map(|i| {
            at(
                &wood.colour,
                &s,
                Vec3::new(0.0, -50.0, 5.0 + i as f32 * 4.5),
            )[0]
        })
        .collect();
    assert!(values.len() > 3, "{values:?}");
    let other = material(
        &[source(&s)],
        &paint::MaterialFill {
            seed: 9,
            ..paint::MaterialFill::of(paint::MaterialKind::Wood)
        },
    )
    .unwrap();
    assert_ne!(wood.colour, other.colour);
}

/// Two boxes in steps, each in its own half of the texture: a cube
/// (0 to 100 high) and a lower box to its right (x 50 to 150, top at 50).
fn steps() -> PaintSurface {
    let half = |dx: f32| {
        let mut m = PrimitiveKind::Cube.standard().mesh();
        let faces: Vec<_> = m.faces().map(|(f, _)| f).collect();
        let squeeze = glam::Affine2::from_translation(glam::Vec2::new(dx, 0.0))
            * glam::Affine2::from_scale(glam::Vec2::splat(0.5));
        mesh::uvs::transform_uvs(&mut m, &faces, &[], squeeze);
        m
    };
    let mut l = half(0.0);
    mesh::parts::append(
        &mut l,
        &half(0.5),
        glam::Mat4::from_translation(Vec3::new(100.0, 0.0, -50.0)),
    );
    PaintSurface::of(&l)
}

#[test]
fn light_and_shade_warms_what_faces_the_sun_and_cools_the_rest() {
    let s = cube();
    let l = paint::Lighting::default();
    let image = lighting(&[source(&s)], &l).unwrap();
    // The default sun is high, from the front left.
    let top = at(&image, &s, Vec3::new(0.0, 0.0, 100.0));
    let back = at(&image, &s, Vec3::new(0.0, 50.0, 50.0));
    assert!(top[0] > 230 && top[2] < 200, "warm light on top: {top:?}");
    assert!(back[2] > back[0], "cool shade at the back: {back:?}");
    assert_eq!(at(&image, &s, Vec3::new(50.0, 0.0, 50.0))[3], 255);
}

#[test]
fn light_and_shade_casts_shadows_when_asked() {
    let s = steps();
    // A low sun from the left, hard-edged.
    let l = paint::Lighting {
        around: 180.0,
        height: 30.0,
        softness: 0.0,
        ..paint::Lighting::default()
    };
    let lit = |shadows: bool, p: Vec3| {
        let image = lighting(&[source(&s)], &paint::Lighting { shadows, ..l }).unwrap();
        at(&image, &s, p)
    };
    // The lower box's top, just right of the cube, is in its shadow;
    // further right the sun passes over the cube.
    let near = Vec3::new(56.0, 0.0, 50.0);
    let far = Vec3::new(140.0, 0.0, 50.0);
    assert_eq!(lit(true, near), l.shade, "in the cube's shadow");
    assert_eq!(lit(true, far), l.light, "in the sun");
    assert_eq!(lit(false, near), l.light, "no shadows asked");
}

#[test]
fn a_gradient_runs_across_each_part_or_uv_piece_when_asked() {
    let s = steps();
    let g = |span| paint::Gradient {
        from: [0, 0, 0, 255],
        to: [200, 200, 200, 255],
        span,
        ..paint::Gradient::default()
    };
    // The lower box's top, at 50 of the shapes' -50 to 100 together.
    let top = Vec3::new(100.0, 0.0, 50.0);
    let object = gradient(&[source(&s)], &g(paint::GradientSpan::Object)).unwrap();
    let mid = at(&object, &s, top)[0];
    assert!(
        (mid as i32 - 133).abs() < 6,
        "two thirds up the whole: {mid}"
    );
    // Each part from its own bottom to its own top: the lower box's top
    // is the top of its gradient.
    let parts = gradient(&[source(&s)], &g(paint::GradientSpan::Part)).unwrap();
    assert!(at(&parts, &s, top)[0] > 195);
    assert!(at(&parts, &s, Vec3::new(100.0, -50.0, -48.0))[0] < 8);
    // Each UV piece: a side runs bottom to top on its own; the top face
    // is flat, so it is all one end.
    let pieces = gradient(&[source(&s)], &g(paint::GradientSpan::UvPiece)).unwrap();
    let side_low = at(&pieces, &s, Vec3::new(0.0, -50.0, 2.0))[0];
    let side_high = at(&pieces, &s, Vec3::new(0.0, -50.0, 98.0))[0];
    assert!(side_low < 10 && side_high > 190, "{side_low} {side_high}");
}

#[test]
fn a_bake_says_how_far_it_is_and_can_be_cancelled() {
    let s = cube();
    let settings = BakeSettings {
        rays: 4,
        ..BakeSettings::default()
    };
    let progress = Progress::default();
    let image = bake_watched(&[source(&s)], BakeKind::Occlusion, &settings, &progress).unwrap();
    assert!(progress.share() > 0.9, "{}", progress.share());
    assert_eq!(
        image,
        bake(&[source(&s)], BakeKind::Occlusion, &settings).unwrap(),
        "watching changes nothing"
    );
    let cancelled = Progress::default();
    cancelled
        .cancel
        .store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(bake_watched(&[source(&s)], BakeKind::Occlusion, &settings, &cancelled).is_none());
    assert_eq!(Progress::default().share(), 0.0);
}

/// An eight-sided cylinder (sides 45° apart), shaded as `hardness` says.
fn round(hardness: mesh::Hardness) -> PaintSurface {
    let params = mesh::CylinderParams {
        sides: 8,
        ..mesh::CylinderParams::default()
    };
    PaintSurface::shaded(&mesh::Primitive::Cylinder(params).mesh(), hardness)
}

/// Its height range and one corner of its round side, for samples.
fn round_corner() -> (f32, f32, Vec3) {
    let params = mesh::CylinderParams {
        sides: 8,
        ..mesh::CylinderParams::default()
    };
    let m = mesh::Primitive::Cylinder(params).mesh();
    let (lo, hi) = m.vertices().fold((f32::MAX, f32::MIN), |(lo, hi), (_, p)| {
        (lo.min(p.z), hi.max(p.z))
    });
    let corner = m
        .vertices()
        .map(|(_, p)| p)
        .find(|p| p.z == hi && p.truncate().length() > 1.0)
        .unwrap();
    (lo, hi, corner)
}

#[test]
fn light_and_shade_flows_round_a_smooth_shape_instead_of_stepping() {
    let smooth = round(mesh::Hardness::ByAngle(50.0));
    let flat = round(mesh::Hardness::ByAngle(0.0));
    let (lo, hi, _) = round_corner();
    let l = paint::Lighting {
        around: 0.0,
        height: 10.0,
        softness: 1.0,
        shadows: true,
        ..paint::Lighting::default()
    };
    // The largest change between neighbouring samples around the side.
    let biggest_step = |s: &PaintSurface| {
        let image = lighting(&[source(s)], &l).unwrap();
        let z = (lo + hi) / 2.0;
        let values: Vec<i32> = (0..96)
            .map(|i| {
                let a = i as f32 / 96.0 * std::f32::consts::TAU;
                let p = Vec3::new(a.cos() * 49.0, a.sin() * 49.0, z);
                at(&image, s, p)[0] as i32
            })
            .collect();
        values
            .windows(2)
            .map(|w| (w[0] - w[1]).abs())
            .max()
            .unwrap()
    };
    let (soft, hard) = (biggest_step(&smooth), biggest_step(&flat));
    assert!(soft * 2 < hard, "smooth {soft}, flat {hard}");
}

#[test]
fn edges_skip_a_smooth_shapes_facets_but_keep_its_rims() {
    let settings = BakeSettings {
        edge_width: 0.05,
        ..BakeSettings::default()
    };
    let (lo, hi, corner) = round_corner();
    // Halfway up the line where two sides meet, a little inside.
    let side_edge = Vec3::new(corner.x * 0.99, corner.y * 0.99, (lo + hi) / 2.0);
    // Where the top meets the side, in the middle of a side.
    let rim = Vec3::new(corner.x * 0.95, corner.y * 0.95, hi - 0.5);
    let smooth = round(mesh::Hardness::ByAngle(50.0));
    let curvature = bake(&[source(&smooth)], BakeKind::Curvature, &settings).unwrap();
    let facet = at(&curvature, &smooth, side_edge)[0] as i32;
    assert!((facet - 128).abs() < 8, "a facet stays grey: {facet}");
    assert!(at(&curvature, &smooth, rim)[0] > 180, "the rim is an edge");
    let edges = smart_mask(
        &[source(&smooth)],
        &paint::SmartMask {
            noise: 0.0,
            ..paint::SmartMask::of(paint::SmartKind::Edges)
        },
    )
    .unwrap();
    assert!(
        shown(&edges, &smooth, side_edge) < 30,
        "no highlight down the side"
    );
    // Shaded flat, the same line is an edge, as before.
    let flat = round(mesh::Hardness::ByAngle(0.0));
    let curvature = bake(&[source(&flat)], BakeKind::Curvature, &settings).unwrap();
    assert!(at(&curvature, &flat, side_edge)[0] > 150);
}

#[test]
fn a_surface_of_bare_triangles_shades_flat() {
    let s = cube();
    let bare = PaintSurface::from_triangles(s.triangles().to_vec());
    for i in 0..bare.triangles().len() {
        assert_eq!(bare.shading(i), [bare.triangles()[i].normal; 3]);
    }
    assert_eq!(bare.shading(usize::MAX), [Vec3::ZERO; 3]);
}

#[test]
fn a_ray_straight_down_a_flat_shapes_rim_meets_it() {
    // A flat square: its box has no height, and a ray down its very edge
    // (a texel at a UV piece's rim) used to miss the box though it meets
    // the triangle.
    let (a, b, c, d) = (
        glam::Vec3::new(-50.0, -50.0, 0.0),
        glam::Vec3::new(50.0, -50.0, 0.0),
        glam::Vec3::new(50.0, 50.0, 0.0),
        glam::Vec3::new(-50.0, 50.0, 0.0),
    );
    let rays = crate::rays::Rays::of_triangles(vec![[a, b, c], [a, c, d]]);
    let down = -glam::Vec3::Z;
    for at in [
        glam::Vec3::new(50.000_004, 26.9, 1.0),
        glam::Vec3::new(-23.6, -50.0, 1.0),
        glam::Vec3::new(-50.0, -50.0, 1.0),
    ] {
        let d = rays.hit(at, down, 2.0);
        assert!(d.is_some_and(|d| (d - 1.0).abs() < 1e-4), "{at:?}");
    }
    // Clearly off it: still a miss.
    assert!(
        rays.hit(glam::Vec3::new(51.0, 0.0, 1.0), down, 2.0)
            .is_none()
    );
}

#[test]
fn a_blocked_ray_is_one_that_hits_something() {
    let ball = mesh::samples::heavy_ball(3_000, 50.0);
    let s = PaintSurface::of(&ball);
    let rays = Rays::of(&s);
    let points: Vec<[Vec3; 3]> = s.triangles().iter().map(|t| t.points).collect();
    let (mut hits, mut misses) = (0, 0);
    for i in 0..400u32 {
        let turn = i as f32 * 2.4;
        let origin = Vec3::new(
            turn.cos() * 70.0,
            turn.sin() * 70.0,
            (i % 17) as f32 * 8.0 - 60.0,
        );
        let direction = (Vec3::new(0.0, 0.0, (i % 5) as f32 * 30.0 - 60.0) - origin).normalize();
        let reach = 10.0 + i as f32 * 0.4;
        // The nearest of all of them, one by one.
        let plain = points
            .iter()
            .filter_map(|p| paint::surface::ray_triangle(origin, direction, p))
            .filter(|d| *d <= reach)
            .reduce(f32::min);
        assert_eq!(rays.hit(origin, direction, reach), plain, "{i}");
        assert_eq!(rays.blocked(origin, direction, reach), plain.is_some());
        hits += usize::from(plain.is_some());
        misses += usize::from(plain.is_none());
    }
    assert!(hits > 50 && misses > 50, "{hits} {misses}");
}
