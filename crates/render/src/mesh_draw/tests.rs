//! Tests of [`MeshGeometry`] and how objects are placed.

use super::*;
use crate::streams::RANGE_COST_BYTES;
use mesh::PrimitiveKind;

#[test]
fn vertex_colours_split_vertices_where_they_differ() {
    let mut sphere = PrimitiveKind::Sphere.standard().mesh();
    let plain = MeshGeometry::new(&sphere);
    assert!(plain.vertices().all(|v| v.colour == [255; 4]));
    // One polygon's corners red: its points get a second vertex (where
    // a UV seam hadn't split them already).
    let (face, list) = sphere.faces().next().map(|(f, l)| (f, l.to_vec())).unwrap();
    let corners: Vec<_> = list.iter().map(|v| (face, *v, [255, 0, 0, 255])).collect();
    mesh::colours::set_colours(&mut sphere, &corners);
    let painted = MeshGeometry::new(&sphere);
    let added = painted.vertex_count() - plain.vertex_count();
    assert!(added >= list.len() - 1 && added <= list.len(), "{added}");
    let red = painted
        .vertices()
        .filter(|v| v.colour == [255, 0, 0, 255])
        .count();
    assert_eq!(red, list.len());
}

#[test]
fn a_mask_is_shaded_in_every_vertex_of_its_points() {
    let cube = PrimitiveKind::Cube.standard().mesh();
    let mut geometry = MeshGeometry::new(&cube);
    let mut shade = vec![0u8; cube.point_slot_count()];
    shade[0] = 255;
    shade[1] = 100;
    let before = geometry.hot.clone();
    let all = geometry.shade_points(&cube, &shade, None);
    assert_eq!(all.cold, vec![0..24]);
    assert!(all.hot.is_empty(), "a mask changes the cold stream only");
    let alphas = |g: &MeshGeometry, a: u8| g.vertices().filter(|v| v.colour[3] == a).count();
    // Each cube corner has three vertices, one per side.
    assert_eq!(alphas(&geometry, 0), 3);
    assert_eq!(alphas(&geometry, 155), 3);
    assert_eq!(alphas(&geometry, 255), 18);
    // Only the points that changed: their vertices are uploaded.
    shade[1] = 0;
    let some = geometry.shade_points(&cube, &shade, Some(&[VertexId::from_raw(1)]));
    assert!(some.cold_vertices() > 0 && some.cold_vertices() < 24);
    assert!(some.hot.is_empty());
    assert_eq!(alphas(&geometry, 155), 0);
    assert_eq!(alphas(&geometry, 255), 21);
    assert_eq!(geometry.hot, before, "places and shading untouched");
}

#[test]
fn soft_edges_share_vertices_and_hard_edges_split_them() {
    let sphere = PrimitiveKind::Sphere.standard().mesh();
    let geometry = MeshGeometry::new(&sphere);
    // A smooth sphere: about one vertex per point (the poles' n-gons
    // and seams aside), far fewer than one per corner.
    let corners = sphere.face_layout().1.len();
    assert!(geometry.vertex_count() < corners / 2);
    let cube = PrimitiveKind::Cube.standard().mesh();
    let geometry = MeshGeometry::new(&cube);
    assert_eq!(geometry.vertex_count(), 24, "every corner its own side");
    assert_eq!(geometry.triangles.len(), 12 * 3);
    assert_eq!(geometry.edges.len(), 12 * 2);
    assert!((geometry.edge_length - 100.0).abs() < 1e-3, "a 1 m cube");
    // Each side's normals point straight out.
    for t in geometry.triangles.chunks(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(geometry.hot[i as usize].position));
        let face = (b - a).cross(c - a).normalize();
        let n = Vec3::from(geometry.hot[t[0] as usize].normal);
        assert!((face - n).length() < 1e-5);
    }
}

#[test]
fn vertices_split_where_the_uvs_do() {
    // A sphere: smooth all over, but cut open along its seam and poles
    // in the texture; every corner's vertex carries its own UV.
    let sphere = PrimitiveKind::Sphere.standard().mesh();
    let geometry = MeshGeometry::new(&sphere);
    let uvs = mesh::uvs::Uvs::of(&sphere).unwrap();
    let (_, corners) = sphere.face_layout();
    for k in 0..corners.len() {
        let v = geometry.corner_vertex[k] as usize;
        assert_eq!(geometry.cold[v].uv, uvs.at(k).to_array(), "corner {k}");
    }
    assert!(geometry.uv_density > 0.0);
    // Without UVs, nothing more is split and the density is 0.
    let mut bare = sphere.clone();
    bare.remove_attribute(mesh::attributes::UV);
    let plain = MeshGeometry::new(&bare);
    assert!(plain.vertex_count() < geometry.vertex_count());
    assert_eq!(plain.uv_density, 0.0);
}

#[test]
fn moving_points_updates_only_what_is_around_them() {
    let before = mesh::samples::heavy_ball(2000, 100.0);
    let mut geometry = MeshGeometry::new(&before);
    let mut after = before.clone();
    let moved: Vec<VertexId> = before
        .vertices()
        .map(|(v, _)| v)
        .skip(500)
        .take(3)
        .collect();
    for v in &moved {
        let p = after.position(*v).unwrap();
        after.set_position(*v, p + Vec3::Z * 10.0);
    }
    assert!(after.same_structure(&before));
    let cold = geometry.cold.clone();
    let update = geometry.moved(&after, &moved);
    let updated = update.hot_vertices();
    assert!(
        updated > 0 && updated < geometry.vertex_count() / 4,
        "{updated}"
    );
    assert!(update.cold.is_empty(), "a move changes the hot stream only");
    assert_eq!(geometry.cold, cold);
    // The result is the same as building afresh.
    assert_close(&geometry, &MeshGeometry::new(&after));
}

#[test]
fn shading_by_angle_smooths_marked_edges_and_says_when_to_rebuild() {
    // A cylinder with every edge marked hard, as after an extrude.
    let mut cylinder = PrimitiveKind::Cylinder.standard().mesh();
    let edges: Vec<mesh::EdgeKey> = cylinder.edges().to_vec();
    for e in &edges {
        let (a, b) = e.ends();
        cylinder.set_hard(a, b, true);
    }
    let marked = MeshGeometry::new(&cylinder);
    let by_angle = MeshGeometry::shaded(&cylinder, mesh::Hardness::ByAngle(30.0));
    assert_eq!(by_angle.hardness(), mesh::Hardness::ByAngle(30.0));
    // Smooth sides share their shading: at a rim point, one direction for
    // the sides and one for the cap, where the marks gave each side its
    // own. (Each side has vertices of its own all the same: it is large
    // enough to bring its true facing, decision 0372.)
    let directions = |geometry: &MeshGeometry| {
        let bits = |v: &HotVertex| (v.position.map(f32::to_bits), v.normal.map(f32::to_bits));
        let all: std::collections::HashSet<_> = geometry.hot.iter().map(bits).collect();
        all.len()
    };
    let (smooth, hard) = (directions(&by_angle), directions(&marked));
    assert!(smooth * 4 < hard * 3, "{smooth} vs {hard}");
    // Moving a cap up keeps every edge as it was: it can follow.
    let top: Vec<VertexId> = cylinder
        .vertices()
        .filter(|(_, p)| p.z > 50.0)
        .map(|(v, _)| v)
        .collect();
    let mut taller = cylinder.clone();
    for v in &top {
        let p = taller.position(*v).unwrap();
        taller.set_position(*v, p + Vec3::Z * 30.0);
    }
    assert!(by_angle.can_follow(&cylinder, &taller, &top));
    assert!(marked.can_follow(&cylinder, &taller, &top));
    // Pulling one rim point far out folds the side panels beside it
    // sharply: build it afresh.
    let corner = *top
        .iter()
        .max_by(|a, b| {
            let x = |v: &VertexId| cylinder.position(*v).unwrap().x;
            x(a).total_cmp(&x(b))
        })
        .unwrap();
    let mut pulled = cylinder.clone();
    let p = pulled.position(corner).unwrap();
    pulled.set_position(corner, p + Vec3::X * 200.0);
    assert!(!by_angle.can_follow(&cylinder, &pulled, &[corner]));
    assert!(marked.can_follow(&cylinder, &pulled, &[corner]));
}

#[test]
fn custom_normals_are_drawn_and_always_rebuilt() {
    // A cube with weighted normals and every edge smoothed over: each
    // vertex points out of its corner (decision 0148).
    let cube = PrimitiveKind::Cube.standard().mesh();
    let options = mesh::weighted_normals::WeightedNormalsOptions {
        keep_hard_edges: false,
        ..Default::default()
    };
    let smooth = mesh::weighted_normals::weighted_normals(&cube, &options, mesh::Hardness::Marked);
    let geometry = MeshGeometry::new(&smooth);
    let middle = smooth.bounds().unwrap().centre();
    for v in geometry.vertices() {
        let out = (Vec3::from(v.position) - middle).normalize();
        assert!(Vec3::from(v.normal).dot(out) > 0.999);
    }
    // Moving a point can't be followed: the normals are set.
    let (v, p) = smooth.vertices().next().unwrap();
    let mut moved = smooth.clone();
    moved.set_position(v, p + Vec3::Z);
    assert!(!geometry.can_follow(&smooth, &moved, &[v]));
}

#[test]
fn loose_points_and_empty_meshes_are_fine() {
    let mut mesh = PrimitiveKind::Plane.standard().mesh();
    mesh.add_vertex(Vec3::splat(5.0)).unwrap();
    let geometry = MeshGeometry::new(&mesh);
    assert!(
        geometry.vertices().any(|v| v.position == [5.0, 5.0, 5.0]),
        "the loose point can be shown"
    );
    let empty = MeshGeometry::new(&Mesh::new());
    assert!(empty.hot.is_empty() && empty.cold.is_empty() && empty.triangles.is_empty());
    assert_eq!(empty.vertex(0), None);
}

#[test]
fn deleted_polygons_are_left_out() {
    let mut cube = PrimitiveKind::Cube.standard().mesh();
    let top = cube
        .faces()
        .find(|(f, _)| cube.face_normal(*f).z > 0.9)
        .unwrap()
        .0;
    assert_eq!(cube.delete_faces(&[top]), 1);
    let geometry = MeshGeometry::new(&cube);
    assert_eq!(geometry.triangles.len(), 5 * 2 * 3, "five sides left");
}

#[test]
fn materials_split_vertices_where_they_meet_and_keep_shading() {
    let mut sphere = PrimitiveKind::Sphere.standard().mesh();
    let plain = MeshGeometry::new(&sphere);
    assert!(plain.vertices().all(|v| v.material == 0));
    // The top half another material: the vertices along the middle
    // are doubled, one for each material, with the same normal.
    let bounds = sphere.bounds().unwrap();
    let middle = (bounds.min.z + bounds.max.z) / 2.0;
    let top: Vec<mesh::FaceId> = sphere
        .faces()
        .map(|(f, _)| f)
        .filter(|f| {
            let points = sphere.face(*f).unwrap();
            let z = points
                .iter()
                .map(|v| sphere.position(*v).unwrap().z)
                .sum::<f32>();
            z / points.len() as f32 > middle
        })
        .collect();
    let outcome = mesh::material::set_material(&mut sphere, &top, 3);
    let split = MeshGeometry::new(&sphere);
    assert_eq!(outcome.matched, top.len());
    assert!(split.vertex_count() > plain.vertex_count());
    assert_eq!(split.triangles.len(), plain.triangles.len());
    let of = |material| split.vertices().filter(|v| v.material == material).count();
    assert!(of(3) > 0 && of(0) > 0);
    for pair in split.triangles.chunks(3) {
        let materials: Vec<u32> = pair
            .iter()
            .map(|i| split.cold[*i as usize].material)
            .collect();
        assert!(
            materials.windows(2).all(|w| w[0] == w[1]),
            "one material each"
        );
    }
    // Moving a point on the seam reshades both its vertices.
    let mut geometry = split.clone();
    let seam = sphere
        .vertices()
        .find(|(_, p)| (p.z - middle).abs() < 1e-3)
        .unwrap()
        .0;
    let mut after = sphere.clone();
    let p = after.position(seam).unwrap();
    after.set_position(seam, p * 1.2);
    let moved = after.moved_since(&sphere).unwrap();
    geometry.moved(&after, &moved);
    let fresh = MeshGeometry::new(&after);
    let at = |g: &MeshGeometry| {
        let mut found: Vec<[i32; 7]> = g
            .vertices()
            .map(|v| {
                let q = |x: f32| (x * 1000.0).round() as i32;
                [
                    q(v.position[0]),
                    q(v.position[1]),
                    q(v.position[2]),
                    q(v.normal[0]),
                    q(v.normal[1]),
                    q(v.normal[2]),
                    v.material as i32,
                ]
            })
            .collect();
        found.sort_unstable();
        found
    };
    assert_eq!(at(&geometry), at(&fresh));
}

#[test]
fn palettes_pack_colours_and_fill_past_the_last() {
    assert_eq!(palette(&[]), [0; PALETTE_SIZE]);
    let p = palette(&[[1.0, 0.0, 0.0], [0.0, 0.5, 1.0]]);
    assert_eq!(p[0], 0xFF00_00FF);
    assert_eq!(p[1], 0xFFFF_8000);
    assert_eq!(p[2], p[0], "past the last: the first colour");
    assert_eq!(p[PALETTE_SIZE - 1], p[0]);
}

#[test]
fn mirrored_placements_are_marked() {
    let draw = |model| MeshDraw {
        full_detail: false,
        key: 1,
        model,
        edge_color: [1.0; 4],
        edges: true,
        faces: true,
        points: Some(([1.0; 4], 6.0)),
        faintest: 0.25,
        palette: [0; PALETTE_SIZE],
        surface: SurfaceDraw::Plain,
        outline: None,
        selected: false,
    };
    let plain = ObjectUniforms::new(&draw(Mat4::IDENTITY), 10.0);
    assert_eq!(plain.options, [6.0, 1.0, 10.0, 0.25]);
    let mirrored = ObjectUniforms::new(&draw(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0))), 10.0);
    assert_eq!(mirrored.options[1], -1.0);
    let doubled = ObjectUniforms::new(&draw(Mat4::from_scale(Vec3::splat(2.0))), 10.0);
    assert_eq!(
        doubled.options[2], 20.0,
        "edges look longer on a scaled-up shape"
    );
}

/// Both hold the same vertices: the cold stream exactly, places and
/// shading within rounding (a geometry made afresh adds its normals up in
/// another order than one that followed a move).
fn assert_close(a: &MeshGeometry, b: &MeshGeometry) {
    assert_eq!(a.vertex_count(), b.vertex_count());
    assert_eq!(a.cold, b.cold);
    for (i, (x, y)) in a.hot.iter().zip(&b.hot).enumerate() {
        let place = (Vec3::from(x.position) - Vec3::from(y.position)).length();
        let normal = (Vec3::from(x.normal) - Vec3::from(y.normal)).length();
        assert!(place < 1e-4 && normal < 1e-4, "vertex {i}: {x:?} {y:?}");
    }
}

/// A stream's bits, for comparing exactly.
fn bits(hot: &[HotVertex]) -> Vec<u32> {
    bytemuck::cast_slice(hot).to_vec()
}

/// A bumpy ball of about `polygons` polygons dressed with everything a
/// vertex can carry: a second material on its upper half (vertices
/// doubled along the seam), red vertex colours on a band of polygons, a
/// cap of hard edges at the top and a point no polygon uses.
fn dressed_ball(polygons: usize) -> Mesh {
    let mut ball = mesh::samples::heavy_ball(polygons, 100.0);
    let height = |ball: &Mesh, f: mesh::FaceId| {
        let own = ball.face(f).unwrap();
        own.iter()
            .map(|v| ball.position(*v).unwrap().z)
            .sum::<f32>()
            / own.len() as f32
    };
    let faces: Vec<mesh::FaceId> = ball.faces().map(|(f, _)| f).collect();
    let upper: Vec<mesh::FaceId> = faces
        .iter()
        .copied()
        .filter(|f| height(&ball, *f) > 100.0)
        .collect();
    mesh::material::set_material(&mut ball, &upper, 2);
    let band: Vec<(mesh::FaceId, VertexId, [u8; 4])> = faces
        .iter()
        .filter(|f| (60.0..75.0).contains(&height(&ball, **f)))
        .flat_map(|f| {
            let own = ball.face(*f).unwrap();
            own.iter()
                .map(|v| (*f, *v, [255, 0, 0, 255]))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(!band.is_empty());
    mesh::colours::set_colours(&mut ball, &band);
    let cap: Vec<mesh::EdgeKey> = ball
        .edges()
        .iter()
        .copied()
        .filter(|e| {
            let (a, b) = e.ends();
            let (p, q) = (ball.position(a).unwrap(), ball.position(b).unwrap());
            p.z > 150.0 && q.z > 150.0
        })
        .collect();
    assert!(!cap.is_empty());
    for e in cap {
        let (a, b) = e.ends();
        ball.set_hard(a, b, true);
    }
    ball.add_vertex(Vec3::new(0.0, 0.0, 300.0)).unwrap();
    ball
}

/// The points of `mesh` within `reach` of `middle` pushed outwards, as a
/// sculpting dab does: the moved mesh and which points moved.
fn dab(mesh: &Mesh, middle: Vec3, reach: f32) -> (Mesh, Vec<VertexId>) {
    let centre = mesh.bounds().unwrap().centre();
    let moves: Vec<(VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(middle) < reach)
        .map(|(v, p)| {
            let out = (p - centre).normalize_or_zero();
            (v, p + out * 3.0 * (1.0 - p.distance(middle) / reach))
        })
        .collect();
    let mut after = mesh.clone();
    after.set_positions(&moves);
    let moved = after.moved_since(mesh).unwrap();
    (after, moved)
}

/// What the GPU holds of a geometry: its streams as uploaded whole, then
/// only the ranges each update names.
struct OnTheGpu {
    hot: Vec<HotVertex>,
    cold: Vec<ColdVertex>,
}

impl OnTheGpu {
    fn whole(geometry: &MeshGeometry) -> Self {
        Self {
            hot: geometry.hot.clone(),
            cold: geometry.cold.clone(),
        }
    }

    fn upload(&mut self, geometry: &MeshGeometry, update: &VertexUpdate) {
        for range in &update.hot {
            self.hot[range.clone()].copy_from_slice(&geometry.hot[range.clone()]);
        }
        for range in &update.cold {
            self.cold[range.clone()].copy_from_slice(&geometry.cold[range.clone()]);
        }
    }

    /// Nothing on the GPU is older than the geometry.
    fn assert_current(&self, geometry: &MeshGeometry, when: &str) {
        assert_eq!(bits(&self.hot), bits(&geometry.hot), "hot stream {when}");
        assert_eq!(self.cold, geometry.cold, "cold stream {when}");
    }
}

#[test]
fn every_corner_draws_from_a_vertex_holding_what_the_mesh_says() {
    // The two streams together hold what the one vertex record did: for
    // every corner, its point's place, its group's normal, its polygon's
    // material, its own UV and colour, whatever the shading.
    let mut sphere = PrimitiveKind::Sphere.standard().mesh();
    let faces: Vec<mesh::FaceId> = sphere.faces().map(|(f, _)| f).collect();
    mesh::material::set_material(&mut sphere, &faces[..faces.len() / 3], 5);
    let (face, own) = sphere.faces().nth(7).map(|(f, l)| (f, l.to_vec())).unwrap();
    let blue: Vec<_> = own.iter().map(|v| (face, *v, [0, 0, 255, 200])).collect();
    mesh::colours::set_colours(&mut sphere, &blue);
    for (mesh, hardness) in [
        (sphere.clone(), mesh::Hardness::Marked),
        (sphere, mesh::Hardness::ByAngle(30.0)),
        (dressed_ball(600), mesh::Hardness::Marked),
        (
            PrimitiveKind::Cube.standard().mesh(),
            mesh::Hardness::Marked,
        ),
    ] {
        let geometry = MeshGeometry::shaded(&mesh, hardness);
        assert_eq!(geometry.hot.len(), geometry.cold.len());
        assert_eq!(geometry.vertex_point.len(), geometry.vertex_count());
        let (_, normals) = mesh::corner_shading_with(&mesh, hardness);
        let uvs = mesh::uvs::Uvs::of(&mesh);
        let colours = mesh::colours::colours(&mesh);
        let (starts, corners) = mesh.face_layout();
        for (f, pair) in starts.windows(2).enumerate() {
            for k in pair[0] as usize..pair[1] as usize {
                let vertex = geometry.corner_vertex[k] as usize;
                let expected = MeshVertex {
                    position: mesh.position(corners[k]).unwrap().to_array(),
                    normal: normals[k].to_array(),
                    material: mesh::material::slot_of(&mesh, mesh::FaceId::from_raw(f as u32)),
                    uv: uvs.as_ref().map_or([0.0; 2], |u| u.at(k).to_array()),
                    colour: colours.as_ref().map_or([255; 4], |c| c[k]),
                };
                assert_eq!(geometry.vertex(vertex), Some(expected), "corner {k}");
                assert_eq!(geometry.vertex_point[vertex], corners[k].get());
            }
        }
        // Every triangle and edge names vertices that exist.
        let count = geometry.vertex_count() as u32;
        assert!(geometry.triangles.iter().all(|i| *i < count));
        assert!(geometry.edges.iter().all(|i| *i < count));
        assert_eq!(geometry.vertices().count(), geometry.vertex_count());
        assert_eq!(geometry.vertex(geometry.vertex_count()), None);
    }
}

#[test]
fn a_dab_gives_the_same_streams_on_any_number_of_cores() {
    // Enough points for every step to be shared between cores, on a mesh
    // with doubled vertices, hard edges and a loose point.
    let before = dressed_ball(90_000);
    let (after, moved) = dab(&before, Vec3::new(0.0, -100.0, 100.0), 110.0);
    assert!(moved.len() > 20_000, "{}", moved.len());
    let fresh = MeshGeometry::new(&before);
    let on = |cores: usize| {
        mesh::parallel::with_cores(cores, || {
            let found = after.moved_since(&before).unwrap();
            let mut geometry = fresh.clone();
            let update = geometry.moved(&after, &found);
            (found, update, bits(&geometry.hot), geometry)
        })
    };
    let (found, update, hot, geometry) = on(1);
    assert_eq!(found, moved);
    assert!(update.cold.is_empty() && !update.hot.is_empty());
    assert_eq!(geometry.cold, fresh.cold, "the cold stream is untouched");
    assert_close(&geometry, &MeshGeometry::new(&after));
    for cores in [2, 3, 4, 7, 32] {
        let (found_n, update_n, hot_n, geometry_n) = on(cores);
        assert_eq!(found_n, found, "{cores} cores");
        assert_eq!(update_n, update, "{cores} cores");
        assert!(hot_n == hot, "{cores} cores: the same bits");
        assert!(geometry_n.chunks().same_fit(geometry.chunks()), "{cores}");
    }
    // The same shape drawn in chunks (decision 0316): each core gathers
    // its vertices for the chunks' boxes, and the boxes, the vertex
    // holding each side and the chunks left loose come out the same.
    let cut = crate::Chunking {
        from_triangles: 0,
        chunk_triangles: 2000,
    };
    let fresh = MeshGeometry::shaded_in_chunks(&before, mesh::Hardness::Marked, cut);
    assert!(fresh.chunks().list().len() > 80);
    let on = |cores: usize| {
        mesh::parallel::with_cores(cores, || {
            let mut geometry = fresh.clone();
            geometry.moved(&after, &moved);
            geometry
        })
    };
    let alone = on(1);
    assert!(alone.hot == geometry.hot, "the same vertices as whole");
    assert!(alone.chunks().loose() > 0, "a big dab leaves some loose");
    assert!(!alone.chunks().same_fit(fresh.chunks()));
    for cores in [2, 3, 4, 7, 32] {
        assert!(on(cores).chunks().same_fit(alone.chunks()), "{cores} cores");
    }
    // Settled, the boxes are those of the dabbed shape built afresh.
    let mut settled = alone.clone();
    assert!(settled.settle_boxes());
    let (boxes, whole) = settled.chunks().boxes_afresh(&settled.hot);
    let kept: Vec<_> = settled.chunks().list().iter().map(|c| c.bounds).collect();
    assert_eq!((kept, settled.chunks().bounds()), (boxes, whole));
}

#[test]
fn dabs_undo_and_masks_leave_nothing_stale_on_the_gpu() {
    // Many dabs, one over the other and over the seam, each uploaded as
    // the ranges the update names: the GPU's copy is never behind.
    let start = dressed_ball(6_000);
    let mut geometry = MeshGeometry::new(&start);
    let mut gpu = OnTheGpu::whole(&geometry);
    let mut shown = start.clone();
    let mut history = vec![start.clone()];
    let middles = [
        Vec3::new(0.0, -100.0, 100.0),
        Vec3::new(30.0, -90.0, 120.0),
        Vec3::new(-100.0, 0.0, 60.0),
        Vec3::new(0.0, 0.0, 200.0),
        Vec3::new(30.0, -90.0, 120.0),
        Vec3::new(70.0, 70.0, 100.0),
    ];
    for (i, middle) in middles.iter().enumerate() {
        let (after, moved) = dab(&shown, *middle, 25.0 + 6.0 * i as f32);
        assert!(!moved.is_empty());
        let update = geometry.moved(&after, &moved);
        assert!(update.hot_vertices() < geometry.vertex_count());
        gpu.upload(&geometry, &update);
        gpu.assert_current(&geometry, &format!("after dab {i}"));
        assert_close(&geometry, &MeshGeometry::new(&after));
        history.push(after.clone());
        shown = after;
    }
    // A mask over the points of the last dab, then one point of it freed:
    // only the cold stream is uploaded, the hot one is left as it is.
    let mut shade = vec![0u8; shown.point_slot_count()];
    let masked = shown.moved_since(&history[history.len() - 2]).unwrap();
    for v in &masked {
        shade[v.get() as usize] = 200;
    }
    let update = geometry.shade_points(&shown, &shade, Some(&masked));
    assert!(update.hot.is_empty() && update.cold_vertices() >= masked.len());
    gpu.upload(&geometry, &update);
    gpu.assert_current(&geometry, "after masking");
    shade[masked[0].get() as usize] = 0;
    let update = geometry.shade_points(&shown, &shade, Some(&masked[..1]));
    gpu.upload(&geometry, &update);
    gpu.assert_current(&geometry, "after freeing a point");
    let with_mask = |mesh: &Mesh| {
        let mut fresh = MeshGeometry::new(mesh);
        fresh.shade_points(mesh, &shade, None);
        fresh
    };
    assert_close(&geometry, &with_mask(&shown));
    // Undo, step by step back to the start: the points go back, and the
    // mask stays shown.
    for before in history.iter().rev().skip(1) {
        let moved = before.moved_since(&shown).unwrap();
        let update = geometry.moved(before, &moved);
        gpu.upload(&geometry, &update);
        gpu.assert_current(&geometry, "after undo");
        assert_close(&geometry, &with_mask(before));
        shown = before.clone();
    }
    // The mask inverted: every vertex in one pass, the whole cold stream.
    let inverted: Vec<u8> = shade.iter().map(|s| 255 - s).collect();
    let all: Vec<VertexId> = (0..inverted.len() as u32).map(VertexId::from_raw).collect();
    let update = geometry.shade_points(&shown, &inverted, Some(&all));
    assert_eq!(update.cold, vec![0..geometry.vertex_count()]);
    gpu.upload(&geometry, &update);
    gpu.assert_current(&geometry, "after inverting the mask");
    let mut fresh = MeshGeometry::new(&start);
    fresh.shade_points(&start, &inverted, None);
    assert_close(&geometry, &fresh);
}

#[test]
fn a_mask_over_everything_is_the_same_on_any_number_of_cores() {
    let ball = dressed_ball(250_000);
    let fresh = MeshGeometry::new(&ball);
    assert!(fresh.vertex_count() > 2 * MASK_PER_THREAD);
    let shade: Vec<u8> = (0..ball.point_slot_count())
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 7) as u8)
        .collect();
    // One by one, as a few changed points are shaded: the reference.
    let mut reference = fresh.clone();
    let all: Vec<VertexId> = ball.vertices().map(|(v, _)| v).collect();
    for part in all.chunks(ball.point_slot_count() / 8) {
        reference.shade_points(&ball, &shade, Some(part));
    }
    for cores in [1, 2, 3, 5, 64] {
        let mut geometry = fresh.clone();
        let update =
            mesh::parallel::with_cores(cores, || geometry.shade_points(&ball, &shade, None));
        assert_eq!(update.cold, vec![0..geometry.vertex_count()]);
        assert!(geometry.cold == reference.cold, "{cores} cores");
        assert!(geometry.hot == fresh.hot, "{cores} cores");
    }
    // A mask shorter than the points (a stale one): the rest unmasked.
    let mut geometry = fresh.clone();
    geometry.shade_points(&ball, &[255], None);
    let masked = geometry.vertices().filter(|v| v.colour[3] == 0).count();
    assert!((1..10_000).contains(&masked), "{masked}");
}

#[test]
fn loose_points_points_that_are_gone_and_no_points_follow_quietly() {
    let before = dressed_ball(600);
    let mut geometry = MeshGeometry::new(&before);
    let mut gpu = OnTheGpu::whole(&geometry);
    // Nothing moved: nothing to upload.
    assert!(geometry.moved(&before, &[]).is_empty());
    assert!(geometry.shade_points(&before, &[], Some(&[])).is_empty());
    // The loose point moved: only its place changes.
    let loose = before.vertices().last().unwrap().0;
    assert!(before.topology().vertex_faces(loose).is_empty());
    let mut after = before.clone();
    after.set_position(loose, Vec3::new(1.0, 2.0, 3.0));
    let update = geometry.moved(&after, &[loose]);
    assert_eq!(update.hot_vertices(), 1);
    gpu.upload(&geometry, &update);
    gpu.assert_current(&geometry, "after moving the loose point");
    let vertex = geometry.point_vertex[loose.get() as usize] as usize;
    assert_eq!(geometry.hot[vertex].position, [1.0, 2.0, 3.0]);
    assert_eq!(geometry.hot[vertex].normal, [0.0, 0.0, 1.0]);
    // Points that aren't in the mesh are passed over, in a move and in a
    // mask.
    let gone = [VertexId::from_raw(9_999_999)];
    assert!(geometry.moved(&after, &gone).is_empty());
    assert!(geometry.shade_points(&after, &[], Some(&gone)).is_empty());
    assert_close(&geometry, &MeshGeometry::new(&after));
}

#[test]
fn a_dabs_ranges_are_joined_by_what_an_upload_costs() {
    // A dab touches a short run of vertices on each of many rows of the
    // ball: each run one range, never the rows between them.
    let before = mesh::samples::heavy_ball(200_000, 100.0);
    let mut geometry = MeshGeometry::new(&before);
    let (after, moved) = dab(&before, Vec3::new(0.0, -100.0, 100.0), 30.0);
    let update = geometry.moved(&after, &moved);
    let vertices = update.hot_vertices();
    assert!(vertices >= moved.len(), "{vertices} for {}", moved.len());
    assert!(vertices < moved.len() * 2, "{vertices} for {}", moved.len());
    let gap = RANGE_COST_BYTES / std::mem::size_of::<HotVertex>();
    for pair in update.hot.windows(2) {
        assert!(pair[1].start > pair[0].end + gap, "{pair:?} should be one");
    }
    assert!(update.hot.len() > 10 && update.hot.len() < moved.len() / 20);
}
