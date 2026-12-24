//! Tests of the simplified copy: what is kept of a shape, what is never
//! merged, when there is nothing to gain, and how big a shape's edges
//! are on screen.

use super::*;
use crate::MeshGeometry;
use glam::{Vec2, Vec3};
use mesh::{Hardness, Mesh, VertexId};
use std::collections::HashMap;

fn dense_ball() -> Mesh {
    mesh::samples::heavy_ball(20_000, 50.0)
}

/// A cube of 15 000 four-sided polygons with sharp edges and corners.
fn dense_cube() -> Mesh {
    mesh::Primitive::Cube(mesh::CubeParams {
        size: Vec3::splat(100.0),
        segments: [50, 50, 50],
    })
    .mesh()
}

/// A flat sheet of `n` × `n` polygons, `side` wide, at height `z`.
fn sheet(mesh: &mut Mesh, n: usize, side: f32, z: f32, up: bool) {
    let at = |i: usize, j: usize| {
        let step = side / n as f32;
        Vec3::new(i as f32 * step, j as f32 * step, z)
    };
    let mut ids = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            ids.push(mesh.add_vertex(at(i, j)).unwrap());
        }
    }
    let id = |i: usize, j: usize| ids[j * (n + 1) + i];
    for j in 0..n {
        for i in 0..n {
            let mut corners = [id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1)];
            if !up {
                corners.reverse();
            }
            mesh.add_face(&corners).unwrap();
        }
    }
}

/// The copy of `mesh`, however light it is.
fn copy_of(mesh: &Mesh, hardness: Hardness) -> (MeshGeometry, Arc<Mesh>, Simplified) {
    let geometry = MeshGeometry::shaded(mesh, hardness);
    let mesh = Arc::new(mesh.clone());
    let job = geometry.simplifying_from(&mesh, 1).unwrap();
    let copy = job.run().expect("a copy");
    (geometry, mesh, copy)
}

/// Everything that must hold for any copy.
fn assert_sound(geometry: &MeshGeometry, copy: &Simplified) {
    let (hot, cold) = copy.vertices(geometry).unwrap();
    assert_eq!(hot.len(), copy.vertex_count());
    assert_eq!(cold.len(), copy.vertex_count());
    assert_eq!(copy.triangles.len() % 3, 0);
    assert!(copy.triangle_count() > 0);
    for triangle in copy.triangles.chunks(3) {
        // Three different vertices of the copy, at three places.
        assert!(triangle.iter().all(|v| (*v as usize) < hot.len()));
        let at = |i: usize| Vec3::from(hot[triangle[i] as usize].position);
        assert!(at(0) != at(1) && at(1) != at(2) && at(0) != at(2));
    }
    for (i, vertex) in hot.iter().enumerate() {
        let normal = Vec3::from(vertex.normal);
        assert!((normal.length() - 1.0).abs() < 1e-4, "{normal}");
        // Each vertex stands for one of the shape's own, and takes its
        // material, UV and colour.
        let source = copy.sources[i] as usize;
        assert_eq!(cold[i], geometry.cold[source]);
    }
    // The slots' parts follow each other and take the whole list, and
    // every triangle's vertices have its slot's material.
    let mut end = 0;
    for (slot, range) in &copy.slot_ranges {
        assert_eq!(range.start, end);
        end = range.end;
        for v in &copy.triangles[range.start as usize..range.end as usize] {
            assert_eq!(cold[*v as usize].material, *slot);
        }
    }
    assert_eq!(end as usize, copy.triangles.len());
    // Its chunks hold its triangles, and its box its vertices.
    let chunks = copy.chunks();
    assert_eq!(chunks.list().last().unwrap().triangles.end, end);
    let bounds = chunks.bounds().unwrap();
    assert!(hot.iter().all(|v| bounds.contains(Vec3::from(v.position))));
    assert_eq!(
        copy.gpu_bytes(),
        (hot.len() * 40 + copy.triangles.len() * 4) as u64
    );
}

#[test]
fn a_dense_shape_keeps_its_form_with_a_fraction_of_its_triangles() {
    let ball = dense_ball();
    let (geometry, _, copy) = copy_of(&ball, Hardness::Marked);
    assert_sound(&geometry, &copy);
    // About a seventh of the triangles.
    let share = copy.triangle_count() as f64 / geometry.triangle_count() as f64;
    assert!((0.09..0.22).contains(&share), "{share}");
    assert_eq!(copy.full_triangles, geometry.triangle_count());
    // Every point of the copy is one of the shape's own points, where
    // it is, never moved.
    let (hot, _) = copy.vertices(&geometry).unwrap();
    for (vertex, source) in hot.iter().zip(&copy.sources) {
        assert_eq!(vertex.position, geometry.hot[*source as usize].position);
    }
    // No point of the shape is further than a cell's diagonal from the
    // copy's nearest.
    let reach = copy.cell * 3f32.sqrt();
    let copies: Vec<Vec3> = hot.iter().map(|v| Vec3::from(v.position)).collect();
    for (_, point) in ball.vertices().step_by(37) {
        let nearest = copies
            .iter()
            .map(|c| c.distance(point))
            .fold(f32::MAX, f32::min);
        assert!(nearest <= reach, "{nearest} against {reach}");
    }
    // It faces outwards all round, as the ball does (whose flutes lean
    // steeply where they crowd together near its poles).
    let middle = Vec3::new(0.0, 0.0, 50.0);
    for vertex in &hot {
        let out = (Vec3::from(vertex.position) - middle).normalize();
        assert!(Vec3::from(vertex.normal).dot(out) > 0.2, "{vertex:?}");
    }
    // A closed shape stays closed: every edge between two of its
    // triangles is used an even number of times.
    let mut uses: HashMap<(u32, u32), u32> = HashMap::new();
    for t in copy.triangles.chunks(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    assert!(uses.values().all(|n| n % 2 == 0), "the copy has a hole");
}

#[test]
fn sharp_edges_and_corners_stay_exactly_where_they_are() {
    // The point kept of each set is the one that strays least from the
    // planes round it: on a hard edge, a point of the edge; at a
    // corner, the corner.
    let cube = dense_cube();
    let (geometry, _, copy) = copy_of(&cube, Hardness::ByAngle(30.0));
    assert_sound(&geometry, &copy);
    let (hot, _) = copy.vertices(&geometry).unwrap();
    // The copy's box is the cube's, to the last bit: all eight corners
    // are there.
    let (full, simple) = (
        geometry.chunks().bounds().unwrap(),
        copy.chunks().bounds().unwrap(),
    );
    assert_eq!((full.min, full.max), (simple.min, simple.max));
    for corner in full.corners() {
        assert!(
            hot.iter().any(|v| Vec3::from(v.position) == corner),
            "{corner}"
        );
    }
    // Every point of the copy lies on the cube's surface, and faces
    // straight out of one side: the sides stay flat and the edges hard.
    for vertex in &hot {
        let (at, normal) = (Vec3::from(vertex.position), Vec3::from(vertex.normal));
        let on_a_side = (0..3).any(|a| at[a] == full.min[a] || at[a] == full.max[a]);
        assert!(on_a_side, "{at} is inside the cube");
        assert!(normal.abs().max_element() > 0.9999, "{normal} leans");
        let axis = (0..3).find(|a| normal[*a].abs() > 0.5).unwrap();
        let side = if normal[axis] > 0.0 {
            full.max[axis]
        } else {
            full.min[axis]
        };
        assert_eq!(at[axis], side, "a vertex shading for a side it isn't on");
    }
    // Along each of the twelve edges the copy has two vertices at a
    // point, one for each side, as the cube has.
    let on_edge = |at: Vec3| {
        (0..3)
            .filter(|a| at[*a] == full.min[*a] || at[*a] == full.max[*a])
            .count()
            >= 2
    };
    let mut at_edges: HashMap<[u32; 3], u32> = HashMap::new();
    for vertex in hot.iter().filter(|v| on_edge(Vec3::from(v.position))) {
        *at_edges
            .entry(vertex.position.map(f32::to_bits))
            .or_default() += 1;
    }
    assert!(at_edges.len() > 100);
    assert!(at_edges.values().all(|n| *n >= 2), "an edge went soft");
}

#[test]
fn the_two_sides_of_a_thin_wall_are_never_merged() {
    // Two sheets a tenth of a cell apart, joined nowhere: points are
    // only merged along the surface, so each sheet keeps its own.
    let mut wall = Mesh::new();
    sheet(&mut wall, 60, 60.0, 0.0, false);
    sheet(&mut wall, 60, 60.0, 0.3, true);
    let (geometry, _, copy) = copy_of(&wall, Hardness::Marked);
    assert!(copy.cell > 2.9, "the sheets are well inside one cell");
    assert_sound(&geometry, &copy);
    let (hot, _) = copy.vertices(&geometry).unwrap();
    let (mut below, mut above) = (0, 0);
    for vertex in &hot {
        let (z, facing) = (vertex.position[2], vertex.normal[2]);
        if z == 0.0 {
            below += 1;
            assert!(facing < -0.99, "the lower sheet faces down");
        } else {
            assert_eq!(z, 0.3);
            above += 1;
            assert!(facing > 0.99, "the upper sheet faces up");
        }
    }
    assert!(below > 100 && above > 100, "{below} and {above}");
    // No triangle joins one sheet to the other.
    for t in copy.triangles.chunks(3) {
        let z = |i: usize| hot[t[i] as usize].position[2];
        assert!(z(0) == z(1) && z(1) == z(2));
    }
}

#[test]
fn materials_uvs_colours_and_a_mask_come_from_the_shapes_own_vertices() {
    let mut ball = dense_ball();
    let middle = |mesh: &Mesh, face: mesh::FaceId| {
        let own = mesh.face(face).unwrap();
        own.iter().map(|v| mesh.position(*v).unwrap()).sum::<Vec3>() / own.len() as f32
    };
    let left: Vec<mesh::FaceId> = ball
        .faces()
        .map(|(f, _)| f)
        .filter(|f| middle(&ball, *f).x < 0.0)
        .collect();
    mesh::material::set_material(&mut ball, &left, 3);
    let corners = ball.face_layout().1.to_vec();
    let uvs: Vec<Vec2> = corners
        .iter()
        .map(|v| {
            let p = ball.position(*v).unwrap();
            Vec2::new(p.x / 200.0 + 0.5, p.z / 100.0)
        })
        .collect();
    assert!(mesh::uvs::set_uvs(&mut ball, uvs));
    let mut colours = Vec::new();
    for (face, own) in ball.faces() {
        let front = middle(&ball, face).y < 0.0;
        for v in own {
            colours.push((
                face,
                *v,
                if front {
                    [250, 40, 40, 255]
                } else {
                    [40, 40, 250, 255]
                },
            ));
        }
    }
    mesh::colours::set_colours(&mut ball, &colours);
    let mask: Vec<u8> = ball
        .point_slots()
        .map(|p| {
            if p.is_some_and(|p| p.z > 50.0) {
                255
            } else {
                0
            }
        })
        .collect();
    let mut geometry = MeshGeometry::new(&ball);
    geometry.shade_points(&ball, &mask, None);
    let shared = Arc::new(ball);
    let copy = geometry
        .simplifying_from(&shared, 1)
        .unwrap()
        .run()
        .unwrap();
    assert_sound(&geometry, &copy);
    let (hot, cold) = copy.vertices(&geometry).unwrap();
    // Both materials, each on its own half; a vertex for each where
    // they meet.
    let slots: Vec<u32> = copy.slot_ranges.iter().map(|(slot, _)| *slot).collect();
    assert_eq!(slots, [0, 3]);
    let mut own_uv = 0;
    for (vertex, cold) in hot.iter().zip(&cold) {
        let at = Vec3::from(vertex.position);
        // (Within a cell of the border, a vertex of either material may
        // stand at the point kept there.)
        if at.x < -copy.cell {
            assert_eq!(cold.material, 3);
        }
        if at.x > copy.cell {
            assert_eq!(cold.material, 0);
        }
        // Its UV is one point's, never a mix of two: its own point's,
        // or (where vertices of two materials share the point kept) that
        // of its nearest vertex, no more than a cell away.
        let of_place = [at.x / 200.0 + 0.5, at.z / 100.0];
        own_uv += usize::from(cold.uv == of_place);
        let reach = copy.cell * 3f32.sqrt();
        assert!((cold.uv[0] - of_place[0]).abs() <= reach / 200.0, "{at}");
        assert!((cold.uv[1] - of_place[1]).abs() <= reach / 100.0, "{at}");
        // Its colour is one of the two, never a mix.
        let [r, _, b, _] = cold.colour;
        assert!(
            (r, b) == (250, 40) || (r, b) == (40, 250),
            "{:?}",
            cold.colour
        );
        // And the mask is one point's: all or nothing, and right for
        // any place more than a cell from where it ends.
        assert!(cold.colour[3] == 0 || cold.colour[3] == 255);
        if (at.z - 50.0).abs() > copy.cell * 2.0 {
            assert_eq!(cold.colour[3], if at.z > 50.0 { 0 } else { 255 }, "{at}");
        }
    }
    assert!(
        own_uv * 10 > hot.len() * 9,
        "nearly every vertex has its own point's UV"
    );
    assert!(cold.iter().any(|c| c.colour[3] == 0) && cold.iter().any(|c| c.colour[3] == 255));
}

#[test]
fn custom_normals_are_kept_as_they_are_set() {
    // Set, not worked out (decision 0148): a copy's vertex shades with
    // its own vertex's direction, not an average.
    let mut ball = dense_ball();
    let tilted = Vec3::new(0.6, 0.0, 0.8);
    let corners = ball.face_layout().1.len();
    mesh::custom_normals::set_custom_normals(&mut ball, &vec![tilted; corners]);
    assert!(mesh::custom_normals::has_custom_normals(&ball));
    let (geometry, _, copy) = copy_of(&ball, Hardness::Marked);
    let (hot, _) = copy.vertices(&geometry).unwrap();
    for (vertex, source) in hot.iter().zip(&copy.sources) {
        assert_eq!(vertex.normal, geometry.hot[*source as usize].normal);
        assert!(Vec3::from(vertex.normal).distance(tilted) < 1e-4);
    }
}

#[test]
fn only_heavy_shapes_get_a_copy_and_only_one_worth_having() {
    // The app's rule: from 200 000 triangles.
    assert_eq!(SIMPLIFY_FROM_TRIANGLES, 200_000);
    let ball = Arc::new(dense_ball());
    let geometry = MeshGeometry::new(&ball);
    assert!(geometry.triangle_count() < SIMPLIFY_FROM_TRIANGLES);
    assert!(geometry.simplifying(&ball).is_none(), "too light");
    let count = geometry.triangle_count();
    assert!(
        geometry.simplifying_from(&ball, count).is_some(),
        "just heavy enough"
    );
    assert!(geometry.simplifying_from(&ball, count + 1).is_none());
    // The triangles are counted even after the lists are let go of, as
    // the app lets go of them once uploaded.
    let mut light = geometry.clone();
    light.forget_indices();
    assert_eq!(light.triangle_count(), count);
    assert!(
        light
            .simplifying_from(&ball, count)
            .unwrap()
            .run()
            .is_some()
    );
    // A shape that simplifies to nothing: all of it in one cell.
    let mut small = Mesh::new();
    sheet(&mut small, 20, 10.0, 5.0, true);
    let small = Arc::new(small);
    let of_small = MeshGeometry::new(&small);
    let everything = Simplifying {
        cell: 1_000.0,
        ..of_small.simplifying_from(&small, 1).unwrap()
    };
    assert!(everything.run().is_none(), "nothing left of it");
    let job = geometry.simplifying_from(&ball, 1).unwrap();
    // One that keeps most of its triangles (cells smaller than its
    // polygons) isn't worth its memory.
    let nothing_merged = Simplifying {
        cell: job.cell() / 30.0,
        ..job.clone()
    };
    assert!(nothing_merged.run().is_none(), "more than half kept");
    // Cells that make no sense.
    for cell in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e-30] {
        let broken = Simplifying {
            cell,
            ..job.clone()
        };
        assert!(broken.run().is_none(), "{cell}");
    }
    // A shape with no triangles or no size has no copy.
    let empty = Arc::new(Mesh::new());
    assert!(
        MeshGeometry::new(&empty)
            .simplifying_from(&empty, 0)
            .is_none()
    );
    let mut dot = Mesh::new();
    let corners = [(); 3].map(|()| dot.add_vertex(Vec3::ONE).unwrap());
    dot.add_face(&corners).unwrap();
    let dot = Arc::new(dot);
    assert!(MeshGeometry::new(&dot).simplifying_from(&dot, 0).is_none());
}

#[test]
fn a_copy_is_only_made_for_the_shape_the_geometry_shows() {
    let ball = Arc::new(dense_ball());
    let geometry = MeshGeometry::new(&ball);
    // Another shape (other polygons) handed in with this geometry.
    let cube = Arc::new(dense_cube());
    assert!(geometry.simplifying_from(&cube, 1).unwrap().run().is_none());
    // A place that isn't a real number: no copy, the full shape is drawn.
    let mut broken = (*ball).clone();
    broken.set_positions(&[(VertexId::from_raw(40), Vec3::new(f32::NAN, 0.0, 0.0))]);
    let broken = Arc::new(broken);
    assert!(
        geometry
            .simplifying_from(&broken, 1)
            .unwrap()
            .run()
            .is_none()
    );
    // A place too far out to number on the grid.
    let mut far = (*ball).clone();
    far.set_positions(&[(VertexId::from_raw(40), Vec3::splat(1e30))]);
    let far = Arc::new(far);
    assert!(geometry.simplifying_from(&far, 1).unwrap().run().is_none());
    // A copy's vertices can't be read from another shape's geometry.
    let copy = geometry.simplifying_from(&ball, 1).unwrap().run().unwrap();
    assert!(copy.vertices(&MeshGeometry::new(&Mesh::new())).is_none());
}

#[test]
fn the_copy_is_the_same_every_time_on_any_number_of_cores() {
    let ball = Arc::new(dense_ball());
    let geometry = MeshGeometry::shaded(&ball, Hardness::ByAngle(30.0));
    let job = geometry.simplifying_from(&ball, 1).unwrap();
    let first = job.run().unwrap();
    for cores in [1, 2, 3, 8, 32] {
        // The geometry itself is the same on any number of cores too.
        let (again, copy) = mesh::parallel::with_cores(cores, || {
            let again = MeshGeometry::shaded(&ball, Hardness::ByAngle(30.0));
            let copy = again.simplifying_from(&ball, 1).unwrap().run().unwrap();
            (again, copy)
        });
        assert_eq!(copy.sources, first.sources, "{cores}");
        assert_eq!(copy.triangles, first.triangles, "{cores}");
        assert_eq!(copy.slot_ranges, first.slot_ranges, "{cores}");
        assert_eq!(copy.chunks().list(), first.chunks().list(), "{cores}");
        assert_eq!(copy.vertices(&again), first.vertices(&geometry), "{cores}");
    }
}

#[test]
fn a_shape_that_follows_moved_points_gets_a_copy_of_where_they_are_now() {
    // After sculpting, the geometry's tables are as they were (the
    // polygons didn't change); the copy is made from the moved shape.
    let before = dense_ball();
    let mut geometry = MeshGeometry::new(&before);
    let middle = Vec3::new(0.0, 0.0, 50.0);
    let dab: Vec<(VertexId, Vec3)> = before
        .vertices()
        .filter(|(_, p)| p.z > 60.0)
        .map(|(v, p)| (v, middle + (p - middle) * 1.5))
        .collect();
    let mut after = before.clone();
    after.set_positions(&dab);
    geometry.moved(&after, &after.moved_since(&before).unwrap());
    let after = Arc::new(after);
    let copy = geometry.simplifying_from(&after, 1).unwrap().run().unwrap();
    assert_sound(&geometry, &copy);
    let (hot, _) = copy.vertices(&geometry).unwrap();
    let highest = hot.iter().map(|v| v.position[2]).fold(f32::MIN, f32::max);
    assert!(highest > 120.0, "the copy shows the dab: {highest}");
    // The same as a copy of the moved shape built afresh on the same
    // grid, vertex for vertex (shaded by the marks, a move changes no
    // vertex's number; the geometry that followed the move keeps the
    // average edge length it was made with).
    let fresh = MeshGeometry::new(&after);
    let of_fresh = Simplifying {
        cell: copy.cell,
        ..fresh.simplifying_from(&after, 1).unwrap()
    }
    .run()
    .unwrap();
    assert!(copy.sources == of_fresh.sources, "other vertices kept");
    assert!(copy.triangles == of_fresh.triangles, "other triangles");
}

/// A view from `distance` in front of the origin, 1280 × 800 pixels.
fn view_from(distance: f32) -> (Mat4, [u32; 2]) {
    let camera = tools::Camera::looking_at(Vec3::new(0.0, -distance, 0.0), Vec3::ZERO);
    (
        camera.view_projection(Vec2::new(1280.0, 800.0)),
        [1280, 800],
    )
}

fn unit_box() -> Bounds {
    Bounds {
        min: Vec3::splat(-1.0),
        max: Vec3::splat(1.0),
    }
}

#[test]
fn edges_are_measured_where_the_shape_is_nearest_and_the_view_stretches_most() {
    let spacing = |distance: f32, model: Mat4, length: f32| {
        let (view, size) = view_from(distance);
        spacing_on_screen(&view, size, &model, unit_box(), length)
    };
    let one = spacing(1000.0, Mat4::IDENTITY, 1.0).unwrap();
    // A centimetre face on in the middle of the view takes this many
    // pixels; the measure is never under that, and at most a view's
    // corner's stretch over it.
    let (view, size) = view_from(999.0);
    let (a, b) = (view * Vec3::ZERO.extend(1.0), view * Vec3::X.extend(1.0));
    let face_on = ((b.x / b.w - a.x / a.w) * size[0] as f32 * 0.5).abs();
    assert!(one >= face_on * 0.999, "{one} against {face_on}");
    assert!(one <= face_on * 1.45, "{one} against {face_on}");
    // Twice as far, half as big; twice as long, twice as big.
    let far = spacing(2000.0, Mat4::IDENTITY, 1.0).unwrap();
    assert!((one / far - 2.0).abs() < 0.01, "{one} and {far}");
    let long = spacing(1000.0, Mat4::IDENTITY, 2.0).unwrap();
    assert!((long / one - 2.0).abs() < 1e-4);
    // A placement that scales the shape scales its edges: by its
    // biggest stretch, whichever way it is turned or mirrored.
    let scaled = Mat4::from_scale(Vec3::new(1.0, 1.0, 3.0));
    let turned = Mat4::from_rotation_x(0.7) * scaled;
    let mirrored = Mat4::from_scale(Vec3::new(-1.0, 1.0, 3.0));
    for model in [scaled, turned, mirrored] {
        let grown = spacing(1000.0, model, 1.0).unwrap();
        assert!((2.9..3.1).contains(&(grown / one)), "{}", grown / one);
    }
    // A sheared one by no less than it stretches.
    let mut sheared = Mat4::IDENTITY;
    sheared.y_axis.x = 2.0;
    assert!(spacing(1000.0, sheared, 1.0).unwrap() >= one * 2.2);
    // The nearest corner of the box counts: a shape reaching towards
    // the camera is measured there.
    let reaching = Mat4::from_scale(Vec3::new(1.0, 400.0, 1.0));
    let near_end = spacing(1000.0, reaching, 1.0 / 400.0).unwrap();
    assert!(near_end > one * 1.6 / 400.0 * 400.0 / 1.0 / 400.0);
    let (view, size) = view_from(1000.0);
    let near = spacing_on_screen(&view, size, &Mat4::IDENTITY, unit_box(), 1.0).unwrap();
    let nearer = Bounds {
        min: Vec3::new(-1.0, -400.0, -1.0),
        max: Vec3::ONE,
    };
    let at_near_end = spacing_on_screen(&view, size, &Mat4::IDENTITY, nearer, 1.0).unwrap();
    assert!((at_near_end / near - 999.0 / 600.0).abs() < 0.01);
}

#[test]
fn a_shape_at_or_behind_the_camera_cant_be_measured() {
    let (view, size) = view_from(1000.0);
    let at = |y: f32| Mat4::from_translation(Vec3::new(0.0, y, 0.0));
    assert!(spacing_on_screen(&view, size, &at(0.0), unit_box(), 1.0).is_some());
    // Round the camera, and wholly behind it.
    assert!(spacing_on_screen(&view, size, &at(-1000.0), unit_box(), 1.0).is_none());
    assert!(spacing_on_screen(&view, size, &at(-5000.0), unit_box(), 1.0).is_none());
    // Numbers that aren't real.
    let nowhere = Mat4::from_translation(Vec3::new(f32::NAN, 0.0, 0.0));
    assert!(spacing_on_screen(&view, size, &nowhere, unit_box(), 1.0).is_none());
    assert!(spacing_on_screen(&view, size, &at(0.0), unit_box(), f32::NAN).is_none());
    assert!(spacing_on_screen(&Mat4::ZERO, size, &at(0.0), unit_box(), 1.0).is_none());
    // An image of no size is taken as a pixel.
    assert!(spacing_on_screen(&view, [0, 0], &at(0.0), unit_box(), 1.0).is_some());
}

#[test]
fn a_flat_view_measures_the_same_however_far_the_shape_is() {
    let flat = |distance: f32| {
        let mut camera = tools::Camera::looking_at(Vec3::new(0.0, -distance, 0.0), Vec3::ZERO);
        camera.ortho_height = Some(400.0);
        camera.view_projection(Vec2::new(1280.0, 800.0))
    };
    let at = |distance: f32| {
        spacing_on_screen(
            &flat(distance),
            [1280, 800],
            &Mat4::IDENTITY,
            unit_box(),
            1.0,
        )
        .unwrap()
    };
    // 800 pixels show 400 cm: two pixels a centimetre, at any distance.
    assert!((at(500.0) - 2.0).abs() < 1e-3, "{}", at(500.0));
    assert!((at(5000.0) - at(500.0)).abs() < 1e-3);
}
