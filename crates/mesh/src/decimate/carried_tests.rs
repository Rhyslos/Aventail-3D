//! The other UV sets and vertex colours through Subdivide, Decimate,
//! Remesh and Struts (C7 of the December 2026 review).

use crate::colours::{colour_at, colours, has_colours, set_colours};
use crate::decimate::{DecimateOptions, Keep, decimate, decimate_levels, triangle_count};
use crate::remesh::{RemeshOptions, remesh};
use crate::struts::{StrutsOptions, struts};
use crate::subdivide::subdivide;
use crate::*;
use glam::{Vec2, Vec3};

/// A ball with a second UV set of two halves, laid by place so any corner's
/// UV can be checked, and vertex colours by height.
fn ball(sides: u32) -> Mesh {
    let mut mesh = Primitive::Sphere(SphereParams {
        radius: 50.0,
        sides,
        rings: sides / 2,
    })
    .mesh();
    let mut uvs = Vec::new();
    let mut painted = Vec::new();
    for (f, list) in mesh.faces() {
        let right = middle(&mesh, f).x > 0.0;
        for v in list {
            let p = mesh.position(*v).unwrap();
            uvs.push(laid(p, right));
            painted.push((f, *v, by_height(p)));
        }
    }
    assert!(uv_sets::write(&mut mesh, "lightmap", uvs));
    set_colours(&mut mesh, &painted);
    mesh
}

fn middle(mesh: &Mesh, f: FaceId) -> Vec3 {
    let list = mesh.face(f).unwrap();
    let sum: Vec3 = list.iter().map(|v| mesh.position(*v).unwrap()).sum();
    sum / list.len() as f32
}

/// Seen from the side, the right half in the right half of the square.
fn laid(p: Vec3, right: bool) -> Vec2 {
    let u = (p.y + 50.0) / 250.0;
    Vec2::new(if right { u + 0.5 } else { u }, p.z / 100.0)
}

fn by_height(p: Vec3) -> [u8; 4] {
    [(p.z * 2.5).round() as u8, 0, 0, 255]
}

/// The most any corner's second UV set is from where its place says, and
/// any colour from its height's.
fn errors(mesh: &Mesh) -> (f32, f32) {
    let uvs = uv_sets::values(mesh, "lightmap").expect("the lightmap set");
    let painted = colours(mesh).expect("the colours");
    let (mut uv_off, mut colour_off) = (0.0_f32, 0.0_f32);
    let mut c = 0;
    for (_, list) in mesh.faces() {
        // On its own side: one half's UVs, never across both.
        let half = uvs[c].x > 0.45;
        for v in list {
            let p = mesh.position(*v).unwrap();
            uv_off = uv_off.max(uvs[c].distance(laid(p, half)));
            let red = f32::from(painted[c][0]) - f32::from(by_height(p)[0]);
            colour_off = colour_off.max(red.abs());
            c += 1;
        }
    }
    (uv_off, colour_off)
}

#[test]
fn decimate_keeps_the_lightmap_and_the_colours() {
    let ball = ball(32);
    assert_eq!(errors(&ball), (0.0, 0.0));
    for quads in [false, true] {
        for ratio in [0.7, 0.4, 0.1] {
            let options = DecimateOptions {
                ratio,
                quads_where_flat: quads,
                ..Default::default()
            };
            let small = decimate(&ball, &options, Hardness::Marked).unwrap();
            assert!(triangle_count(&small) < triangle_count(&ball));
            // Every point left is one of the ball's own, so exactly.
            let (uv, colour) = errors(&small);
            assert!(uv < 1e-4 && colour < 1.0, "{ratio} {quads}: {uv} {colour}");
            assert_eq!(uv_sets::active_name(&small), uv_sets::active_name(&ball));
        }
    }
    let levels = decimate_levels(&ball, Keep::default(), Hardness::Marked, &[400, 150], false);
    for level in levels.unwrap() {
        assert!(errors(&level).0 < 1e-4);
    }
}

/// The lightmap's own cuts stay as lines, though the shape's first set
/// isn't cut there.
#[test]
fn a_seam_of_the_lightmap_alone_is_kept() {
    let mut plane = Primitive::Plane(PlaneParams {
        width: 100.0,
        depth: 100.0,
        segments: [10, 10],
    })
    .mesh();
    let mut uvs = Vec::new();
    for (f, list) in plane.faces() {
        let right = middle(&plane, f).x > 0.0;
        uvs.extend(
            list.iter()
                .map(|v| laid(plane.position(*v).unwrap(), right)),
        );
    }
    assert!(uv_sets::write(&mut plane, "lightmap", uvs));
    let options = DecimateOptions {
        ratio: 0.05,
        ..Default::default()
    };
    let small = decimate(&plane, &options, Hardness::Marked).unwrap();
    for (f, list) in small.faces() {
        let sides: Vec<f32> = list.iter().map(|v| small.position(*v).unwrap().x).collect();
        let crosses = sides.iter().any(|x| *x > 0.1) && sides.iter().any(|x| *x < -0.1);
        assert!(!crosses, "{f:?} crosses the middle");
    }
}

/// Polygons painted flat, each its own colour, stay flat.
#[test]
fn polygons_of_one_colour_each_stay_so() {
    let mut mesh = Primitive::Sphere(SphereParams {
        radius: 50.0,
        sides: 16,
        rings: 8,
    })
    .mesh();
    let painted: Vec<_> = mesh
        .faces()
        .flat_map(|(f, list)| list.iter().map(move |v| (f, *v)))
        .map(|(f, v)| {
            (
                f,
                v,
                [(f.get() * 7 % 251) as u8, (f.get() % 256) as u8, 9, 255],
            )
        })
        .collect();
    set_colours(&mut mesh, &painted);
    let small = decimate(&mesh, &DecimateOptions::default(), Hardness::Marked).unwrap();
    for (f, list) in small.faces() {
        let first = colour_at(&small, f, list[0]);
        assert!(
            list.iter().all(|v| colour_at(&small, f, *v) == first),
            "{f:?}"
        );
    }
}

#[test]
fn subdivide_keeps_the_lightmap_and_the_colours() {
    let ball = ball(16);
    let smooth = subdivide(&ball, 2, false).unwrap();
    let (uv, colour) = errors(&smooth);
    // The shape is rounded, and its UVs with it: near, not the same.
    assert!(uv < 0.03, "{uv}");
    assert!(colour < 12.0, "{colour}");
    // A corner painted alone keeps its colour, and it fades out evenly.
    let mut cube = Primitive::Cube(CubeParams::default()).mesh();
    let (f, list) = cube.faces().next().map(|(f, l)| (f, l.to_vec())).unwrap();
    let corner = cube.position(list[0]).unwrap();
    set_colours(&mut cube, &[(f, list[0], [0, 0, 0, 255])]);
    let smooth = subdivide(&cube, 1, true).unwrap();
    let all = colours(&smooth).unwrap();
    assert!(all.contains(&[0, 0, 0, 255]), "{corner}");
    assert!(all.contains(&[128, 128, 128, 255]));
    assert_eq!(all.iter().filter(|c| c[0] == 0).count(), 1);
}

#[test]
fn a_remesh_and_struts_take_the_nearest_colours() {
    let ball = ball(24);
    let new = remesh(
        &ball,
        &RemeshOptions {
            voxel_size: 5.0,
            smooth: 0,
        },
    )
    .unwrap();
    let painted = colours(&new).unwrap();
    let mut c = 0;
    for (_, list) in new.faces() {
        for v in list {
            let z = new.position(*v).unwrap().z.clamp(0.0, 100.0);
            let off = f32::from(painted[c][0]) - z * 2.5;
            assert!(off.abs() < 12.0, "{} at {z}", painted[c][0]);
            c += 1;
        }
    }
    // Its UV sets can't come along: only the new one is there.
    assert_eq!(uv_sets::names(&new).len(), 1);

    for keep_faces in [false, true] {
        let options = StrutsOptions {
            keep_faces,
            ..Default::default()
        };
        let bars = struts(&ball, &options, 1_000_000).unwrap();
        let painted = colours(&bars).unwrap();
        let mut c = 0;
        for (_, list) in bars.faces() {
            for v in list {
                let z = bars.position(*v).unwrap().z.clamp(0.0, 100.0);
                let off = f32::from(painted[c][0]) - z * 2.5;
                assert!(off.abs() < 12.0, "{} at {z}", painted[c][0]);
                c += 1;
            }
        }
    }
}

/// Without a lightmap or colours, nothing is added and nothing changes.
#[test]
fn a_plain_shape_gains_no_layers() {
    let plain = Primitive::Sphere(SphereParams::default()).mesh();
    let made = [
        decimate(&plain, &DecimateOptions::default(), Hardness::Marked).unwrap(),
        subdivide(&plain, 1, true).unwrap(),
        remesh(&plain, &RemeshOptions::default()).unwrap(),
        struts(&plain, &StrutsOptions::default(), 1_000_000).unwrap(),
    ];
    for mesh in made {
        assert!(!has_colours(&mesh));
        assert_eq!(uv_sets::names(&mesh).len(), 1);
    }
}
