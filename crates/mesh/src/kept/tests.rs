//! A shape put away comes back with its ids, UVs, seams and slots, shares
//! what is the same, and a damaged one is refused.

use super::*;
use crate::uvs::{UvLayout, set_uvs};
use crate::{CubeParams, Primitive, SphereParams};

fn cube() -> Mesh {
    Primitive::Cube(CubeParams {
        segments: [2, 3, 1],
        ..CubeParams::default()
    })
    .mesh()
}

fn check_same(a: &Mesh, b: &Mesh) {
    assert_eq!(UvLayout::of(a), UvLayout::of(b));
    let faces = |m: &Mesh| -> Vec<(FaceId, Vec<VertexId>, u32)> {
        m.faces()
            .map(|(f, l)| (f, l.to_vec(), crate::material::slot_of(m, f)))
            .collect()
    };
    assert_eq!(faces(a), faces(b));
    let points = |m: &Mesh| m.vertices().collect::<Vec<_>>();
    assert_eq!(points(a), points(b));
    assert_eq!(uv_sets::active_name(a), uv_sets::active_name(b));
}

#[test]
fn it_comes_back_with_its_ids() {
    let mut mesh = cube();
    let gone: Vec<FaceId> = mesh.faces().map(|(f, _)| f).step_by(4).collect();
    mesh.delete_faces(&gone);
    let last = mesh.faces().last().unwrap().0;
    crate::material::set_material(&mut mesh, &[last], 3);
    uv_sets::name_active(&mut mesh, "paint set");
    for mesh in [mesh, Primitive::Sphere(SphereParams::default()).mesh()] {
        let mesh = Arc::new(mesh);
        let kept = KeptShape::of(Arc::clone(&mesh)).unwrap();
        assert!(kept.if_flat().is_none());
        assert!(Arc::ptr_eq(&kept.mesh().unwrap(), &mesh), "nothing copied");
        let flat = kept.put_away(&[]).unwrap();
        assert!(flat.is_valid());
        assert_eq!(Arc::strong_count(&mesh), 1, "the mesh was let go");
        check_same(&kept.mesh().unwrap(), &mesh);
        assert_eq!(kept, KeptShape::of(mesh).unwrap());
        assert_eq!(kept, KeptShape::from_flat((*flat).clone()).unwrap());
    }
}

#[test]
fn another_layout_of_the_same_shape_shares_its_form() {
    let mesh = cube();
    let mut moved = mesh.clone();
    let n = moved.face_layout().1.len();
    assert!(set_uvs(&mut moved, vec![Vec2::splat(0.5); n]));
    let first = KeptShape::of(Arc::new(mesh)).unwrap();
    let second = KeptShape::of(Arc::new(moved.clone())).unwrap();
    assert_ne!(first, second);
    let a = first.put_away(&[]).unwrap();
    let b = second.put_away(&[Arc::clone(&a)]).unwrap();
    assert!(Arc::ptr_eq(&a.form, &b.form));
    assert!(b.own_size() < a.memory_size());
    // A shape with a point moved has a form of its own.
    let v = moved.vertices().next().unwrap().0;
    moved.set_position(v, Vec3::splat(9.0));
    let third = KeptShape::of(Arc::new(moved)).unwrap();
    let c = third.put_away(&[a, b.clone()]).unwrap();
    assert!(!Arc::ptr_eq(&c.form, &b.form));
}

#[test]
fn a_shape_without_uvs_isnt_kept() {
    let mut mesh = cube();
    mesh.remove_attribute(UV);
    assert!(KeptShape::of(Arc::new(mesh)).is_none());
}

#[test]
fn a_damaged_one_is_refused() {
    let good = FlatShape::of(&cube(), &[]).unwrap();
    let with = |change: &dyn Fn(&mut FlatShape, &mut Form)| {
        let mut bad = good.clone();
        let mut form = (*bad.form).clone();
        change(&mut bad, &mut form);
        bad.form = Arc::new(form);
        KeptShape::from_flat(bad)
    };
    assert!(with(&|_, _| {}).is_some());
    let refused = |change: &dyn Fn(&mut FlatShape, &mut Form)| assert!(with(change).is_none());
    refused(&|s, _| s.uvs[1].x = f32::NAN);
    refused(&|s, _| {
        s.uvs.pop();
    });
    refused(&|s, _| s.set = "\n".into());
    refused(&|_, f| f.point_ids[1] = f.point_ids[0]);
    refused(&|_, f| f.face_ids.swap(0, 1));
    refused(&|_, f| f.counts[0] += 1);
    refused(&|_, f| f.counts[0] = u32::MAX);
    refused(&|_, f| {
        f.points.pop();
    });
    refused(&|_, f| f.slots = vec![0]);
    refused(&|_, f| f.slots = vec![64; f.face_ids.len()]);
    // What no mesh can be is found when it is made.
    let odd = |change: &dyn Fn(&mut FlatShape, &mut Form)| {
        let kept = with(change).unwrap();
        assert!(kept.mesh().is_none());
    };
    odd(&|_, f| f.corners[0] = 9999);
    odd(&|_, f| f.corners[0] = f.corners[1]);
    odd(&|_, f| f.points[0].x = f32::INFINITY);
    // A seam that is no edge is left out.
    let kept = with(&|s, _| s.seams.push([5, 9999])).unwrap();
    check_same(&kept.mesh().unwrap(), &cube());
    // The room a reader has to have.
    let mut far = Form::default();
    assert_eq!(far.room(), 0);
    far.point_ids.push(u32::MAX - 1);
    assert!(far.room() > 1 << 32);
}

#[test]
fn only_polygons_with_the_same_points_are_the_same() {
    let then = cube();
    let mut now = then.clone();
    let all: Vec<FaceId> = then.faces().map(|(f, _)| f).collect();
    assert_eq!(same_faces(&then, &now).count(), all.len());
    now.delete_faces(&[all[0]]);
    let corners: Vec<VertexId> = now.face(all[1]).unwrap().to_vec();
    let turned: Vec<VertexId> = corners[1..].iter().chain(&corners[..1]).copied().collect();
    now.replace_corners(all[1], &turned).unwrap();
    let same: Vec<FaceId> = same_faces(&then, &now).collect();
    assert_eq!(same, all[2..]);
}
