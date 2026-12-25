//! The shapes as the brush sees them: made only for a shape the mouse is
//! over, and let go of once that shape is gone (P14 and P15 of the
//! December 2026 review).

use super::tests::{State, camera, harness_for, info};
use super::*;
use egui_kittest::kittest::Queryable;
use glam::{Vec2, Vec3};
use paint::PaintSurface;
use scene::{Command, Object, ObjectId, ObjectKind, PrimitiveKind, Transform};
use std::sync::Arc;

type H = egui_kittest::Harness<'static, State>;

fn cube_at(x: f32, y: f32) -> Object {
    let mut cube = Object::new(ObjectKind::Primitive(PrimitiveKind::Cube.standard()));
    cube.transform.position = Vec3::new(x, y, 0.0);
    cube
}

/// Paint mode with `objects`, nothing selected.
fn painting_beside(objects: Vec<Object>) -> (H, Vec<ObjectId>) {
    let mut workbench = Workbench::new(info(), None);
    let doc = workbench.document_mut();
    doc.execute(Command::InsertMany(objects)).unwrap();
    doc.clear_selection();
    let ids = doc.scene().walk().iter().map(|w| w.0).collect();
    let mut harness = harness_for(workbench);
    harness.run();
    harness.state_mut().workbench.mode = Mode::Paint;
    harness.run();
    (harness, ids)
}

/// Moves the mouse to where `world` shows.
fn point_at(harness: &mut H, world: Vec3) {
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let size = Vec2::new(rect.width(), rect.height());
    let at = camera(harness).project(world, size).unwrap();
    harness.event(egui::Event::PointerMoved(rect.min + egui::vec2(at.x, at.y)));
    harness.step();
    harness.step();
}

fn kept(harness: &H) -> Vec<ObjectId> {
    let mut ids: Vec<ObjectId> = harness
        .state()
        .workbench
        .brushing
        .surfaces
        .keys()
        .copied()
        .collect();
    ids.sort_unstable();
    ids
}

#[test]
fn only_a_shape_under_the_mouse_with_uvs_gets_a_surface() {
    let mut without_uvs = cube_at(0.0, 0.0);
    without_uvs.kind = ObjectKind::Mesh(Arc::new(mesh::samples::heavy_ball(200, 50.0)));
    let (mut harness, ids) =
        painting_beside(vec![without_uvs, cube_at(150.0, 0.0), cube_at(-150.0, 0.0)]);
    assert!(kept(&harness).is_empty(), "none before the mouse is there");
    point_at(&mut harness, Vec3::new(0.0, 0.0, 50.0));
    assert!(kept(&harness).is_empty(), "nothing to paint through");
    point_at(&mut harness, Vec3::new(150.0, 0.0, 50.0));
    assert_eq!(kept(&harness), [ids[1]], "the others stay unmade");
    assert!(
        harness.state().workbench.brushing.surfaces[&ids[1]]
            .2
            .has_uvs()
    );
}

#[test]
fn a_shape_behind_the_one_pointed_at_gets_no_surface() {
    let (mut harness, _) = painting_beside(vec![cube_at(0.0, 0.0)]);
    let camera = camera(&harness);
    let away = (Vec3::new(0.0, 0.0, 50.0) - camera.position).normalize() * 600.0;
    let mut behind = cube_at(0.0, 0.0);
    behind.transform.position = away;
    harness
        .state_mut()
        .workbench
        .document_mut()
        .execute(Command::InsertMany(vec![behind]))
        .unwrap();
    harness.run();
    point_at(&mut harness, Vec3::new(0.0, 0.0, 50.0));
    let ids = harness.state().workbench.document().scene().walk();
    let front = ids
        .iter()
        .map(|(id, _)| *id)
        .find(|id| {
            let scene = harness.state().workbench.document().scene();
            scene.object(*id).unwrap().transform == Transform::default()
        })
        .unwrap();
    assert_eq!(kept(&harness), [front]);
}

/// What is hit, looking at every shape one after another, as it was done
/// before.
fn hit_among_all(
    drawing: &crate::drawing::SceneDrawing,
    surfaces: &[PaintSurface],
    camera: &tools::Camera,
    size: Vec2,
    at: Vec2,
) -> Option<(ObjectId, usize, Vec3)> {
    let ray = camera.ray_through(at, size);
    let mut best: Option<(f32, (ObjectId, usize, Vec3))> = None;
    for (item, surface) in drawing.items.iter().zip(surfaces) {
        let inverse = item.transform.inverse();
        let origin = inverse.transform_point3(ray.origin);
        let direction = inverse.transform_vector3(ray.direction);
        let Some((t, triangle)) = surface.hit(origin, direction) else {
            continue;
        };
        let world = item.transform.transform_point3(origin + direction * t);
        let distance = world.distance(ray.origin);
        if best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, (item.id, triangle, world)));
        }
    }
    best.map(|(_, hit)| hit)
}

#[test]
fn the_same_place_is_hit_as_looking_at_every_shape() {
    let kinds = [
        PrimitiveKind::Cube,
        PrimitiveKind::Sphere,
        PrimitiveKind::Plane,
        PrimitiveKind::Cone,
    ];
    let mut objects: Vec<Object> = (0..12)
        .map(|i| {
            let mut object = cube_at((i % 4) as f32 * 70.0 - 100.0, (i / 4) as f32 * 60.0);
            object.kind = ObjectKind::Primitive(kinds[i % 4].standard());
            object.transform.rotation = Vec3::new(i as f32, i as f32 * 0.3, 0.0);
            object.transform.scale = Vec3::new(1.0, 0.4 + i as f32 * 0.1, 1.3);
            object
        })
        .collect();
    // Two in one place: the one drawn first is hit.
    objects.push(cube_at(200.0, 0.0));
    objects.push(cube_at(200.0, 0.0));
    let (mut harness, _) = painting_beside(objects);
    let camera = camera(&harness);
    let workbench = &mut harness.state_mut().workbench;
    let drawing = Arc::clone(&workbench.drawing.summary().drawing);
    let surfaces: Vec<PaintSurface> = drawing
        .items
        .iter()
        .map(|i| PaintSurface::shaded(&i.drawn, i.hardness))
        .collect();
    let size = Vec2::new(900.0, 700.0);
    let mut hits = 0;
    for y in 0..70 {
        for x in 0..90 {
            let at = Vec2::new(x as f32, y as f32) * 10.0;
            let now = workbench
                .brush_hit(&drawing, &camera, size, at)
                .map(|h| (h.id, h.triangle, h.world));
            assert_eq!(
                now,
                hit_among_all(&drawing, &surfaces, &camera, size, at),
                "{at}"
            );
            hits += usize::from(now.is_some());
        }
    }
    assert!(hits > 200, "{hits}");
}

#[test]
fn surfaces_are_let_go_of_with_their_shapes() {
    let (mut harness, ids) = painting_beside(vec![cube_at(0.0, 0.0), cube_at(150.0, 0.0)]);
    let over = [Vec3::new(0.0, 0.0, 50.0), Vec3::new(150.0, 0.0, 50.0)];
    let both = |harness: &mut H| {
        for world in over {
            point_at(harness, world);
        }
        assert_eq!(kept(harness).len(), 2);
    };
    let away = Vec3::new(-300.0, -300.0, 0.0);
    let after = |harness: &mut H, command: Command| {
        point_at(harness, away);
        harness
            .state_mut()
            .workbench
            .document_mut()
            .execute(command)
            .unwrap();
        harness.run();
        kept(harness)
    };
    both(&mut harness);
    // Moving or selecting one changes no shape.
    let moved = Command::SetTransforms(vec![(ids[1], cube_at(150.0, 9.0).transform)]);
    assert_eq!(after(&mut harness, moved), ids);
    // Out of sight.
    let hide = |visible| Command::SetVisible {
        ids: vec![ids[1]],
        visible,
    };
    assert_eq!(after(&mut harness, hide(false)), [ids[0]]);
    assert_eq!(after(&mut harness, hide(true)), [ids[0]]);
    both(&mut harness);
    // Another shape.
    let kind = scene::Primitive::Cube(mesh::CubeParams {
        size: Vec3::splat(80.0),
        ..Default::default()
    });
    let changed = Command::SetPrimitive {
        ids: vec![ids[1]],
        primitive: kind,
    };
    assert_eq!(after(&mut harness, changed), [ids[0]]);
    both(&mut harness);
    // Deleted.
    assert_eq!(after(&mut harness, Command::Delete(vec![ids[1]])), [ids[0]]);
    // The tab sleeps.
    let freed = harness.state_mut().workbench.sleep();
    assert!(kept(&harness).is_empty() && freed.cpu > 0);
    harness.run();
    // Another project in the same tab.
    point_at(&mut harness, over[0]);
    assert_eq!(kept(&harness), [ids[0]]);
    harness
        .state_mut()
        .workbench
        .opened(Document::new(), "other.avtl".into());
    assert!(kept(&harness).is_empty());
}

#[test]
fn the_real_shapes_surface_goes_when_nothing_is_hidden_any_more() {
    let (mut harness, ids) = painting_beside(vec![cube_at(0.0, 0.0)]);
    let doc = harness.state_mut().workbench.document_mut();
    let set = paint::TextureSet::new(64).unwrap();
    doc.execute(Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    })
    .unwrap();
    let real = |harness: &H| harness.state().workbench.brushing.real_surfaces.len();
    harness.run();
    assert_eq!(real(&harness), 0);
    let workbench = &mut harness.state_mut().workbench;
    let mesh = workbench.document().scene().evaluated(ids[0]).unwrap().mesh;
    let face = mesh.faces().next().unwrap().0;
    workbench.hidden.faces.insert(ids[0], [face].into());
    workbench.hidden.revision += 1;
    // Something is worked out from the whole shape.
    let rename = |harness: &mut H, name: &str| {
        let command = Command::Rename {
            id: ids[0],
            name: name.into(),
        };
        let doc = harness.state_mut().workbench.document_mut();
        doc.execute(command).unwrap();
        harness.run();
    };
    rename(&mut harness, "Half hidden");
    let workbench = &mut harness.state_mut().workbench;
    let drawing = Arc::clone(&workbench.drawing.summary().drawing);
    assert!(workbench.real_surface(&drawing, ids[0]).is_some());
    assert_eq!(real(&harness), 1);
    harness.state_mut().workbench.show_everything();
    rename(&mut harness, "Whole");
    assert_eq!(real(&harness), 0);
}

#[test]
fn a_deleted_shapes_index_is_let_go_of_in_every_mode() {
    // Every heavy shape is indexed for picking as it appears; in the modes
    // that pick nothing, those of deleted shapes stayed for good.
    for mode in [Mode::Model, Mode::Paint, Mode::Points] {
        let mut heavy = cube_at(0.0, 0.0);
        heavy.kind = ObjectKind::Mesh(Arc::new(mesh::samples::heavy_ball(60_000, 50.0)));
        let (mut harness, ids) = painting_beside(vec![heavy]);
        harness.state_mut().workbench.mode = mode;
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection(ids.clone());
        harness.run();
        point_at(&mut harness, Vec3::new(0.0, 0.0, 50.0));
        let indexed = |h: &H| h.state().workbench.components.indexed();
        assert!(indexed(&harness) > 0, "{mode:?}");
        let doc = harness.state_mut().workbench.document_mut();
        doc.execute(Command::Delete(ids)).unwrap();
        harness.run();
        assert_eq!(indexed(&harness), 0, "{mode:?}");
        // Undo shows and indexes it again.
        harness.state_mut().workbench.document_mut().undo().unwrap();
        harness.run();
        assert!(indexed(&harness) > 0, "{mode:?}");
    }
}
