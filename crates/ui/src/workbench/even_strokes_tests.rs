//! Paint laid along the surface in the real workbench (decision 0333):
//! Wrap the standard, dabs spaced on the surface whatever the angle, the
//! brush's rim painting past an edge, tips waiting for the stroke's way,
//! mirror painting, and the ring on the surface.

use super::brushing_tests::{on_screen, painted_pixels, painting, stroke};
use super::tests::State;
use egui::{Event, Modifiers, PointerButton, Pos2};
use glam::Vec3;
use paint::{Alignment, StrokeRecord, Tip};
use std::sync::Arc;

type H = egui_kittest::Harness<'static, State>;

fn strokes(harness: &H) -> Vec<Arc<StrokeRecord>> {
    let doc = harness.state().workbench.document();
    let sets: Vec<_> = doc.scene().paint().sets().collect();
    sets.iter()
        .flat_map(|(_, set)| set.layers.iter().flat_map(|l| l.strokes.clone()))
        .collect()
}

fn drag(harness: &mut H, from: Pos2, to: Pos2) {
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

/// The brush `radius` centimetres on the surface, with `tip`.
fn brush(harness: &mut H, radius: f32, tip: Tip) {
    let settings = &mut harness.state_mut().workbench.attributes.brush;
    settings.size_space = crate::attributes::SizeSpace::Object;
    settings.surface_radius = radius;
    settings.brush.tip = tip;
    settings.brush.spacing = 0.1;
}

fn hover(harness: &mut H, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.run();
}

#[test]
fn wrap_is_the_standard_and_a_kept_brush_keeps_its_own() {
    let mut harness = painting();
    let bench = &harness.state().workbench;
    assert_eq!(bench.attributes.brush.brush.alignment, Alignment::Wrap);
    // A brush kept with an alignment sets it; one kept before alignments
    // leaves the one in use.
    let settings = &mut harness.state_mut().workbench.attributes.brush;
    let mut kept = crate::brush_bar::BrushPreset::of("Mine", settings);
    kept.alignment = Some(Alignment::Camera.index());
    kept.apply(settings);
    assert_eq!(settings.brush.alignment, Alignment::Camera);
    settings.brush.alignment = Alignment::Wrap;
    kept.alignment = None;
    kept.apply(settings);
    assert_eq!(settings.brush.alignment, Alignment::Wrap);
}

#[test]
fn dabs_are_as_far_apart_on_every_side_of_the_cube() {
    // The opening view sees the front, the right side and the top, each
    // turned another way.
    let sides = [
        (Vec3::new(-30.0, -50.0, 50.0), Vec3::new(30.0, -50.0, 60.0)),
        (Vec3::new(50.0, -30.0, 50.0), Vec3::new(50.0, 30.0, 40.0)),
        (Vec3::new(-30.0, 0.0, 100.0), Vec3::new(30.0, 10.0, 100.0)),
    ];
    for alignment in [Alignment::Wrap, Alignment::Planar, Alignment::Uv] {
        for (from, to) in sides {
            let mut harness = painting();
            brush(&mut harness, 5.0, Tip::Round);
            harness
                .state_mut()
                .workbench
                .attributes
                .brush
                .brush
                .alignment = alignment;
            let line = (on_screen(&harness, from), on_screen(&harness, to));
            drag(&mut harness, line.0, line.1);
            let dabs = strokes(&harness)[0].dabs.clone();
            // One centimetre apart, over six moves of the mouse.
            let length = from.distance(to);
            assert!(
                (dabs.len() as f32 - length).abs() < 3.0,
                "{alignment:?}: {} dabs over {length}",
                dabs.len()
            );
            for pair in dabs.windows(2) {
                let gap = pair[0].at.distance(pair[1].at);
                assert!((gap - 1.0).abs() < 0.05, "{alignment:?}: {gap} apart");
            }
        }
    }
}

#[test]
fn a_stroke_over_an_edge_goes_on_evenly() {
    let mut harness = painting();
    brush(&mut harness, 5.0, Tip::Round);
    let from = on_screen(&harness, Vec3::new(20.0, -50.0, 50.0));
    let to = on_screen(&harness, Vec3::new(50.0, -20.0, 50.0));
    drag(&mut harness, from, to);
    let dabs = strokes(&harness)[0].dabs.clone();
    let on = |side: fn(Vec3) -> bool| dabs.iter().filter(|d| side(d.at)).count();
    let (front, right) = (on(|p| p.y < -49.9), on(|p| p.x > 49.9));
    assert!(front > 20 && right > 20, "{front} and {right}");
    // Never farther apart than on a flat, over the edge too.
    for pair in dabs.windows(2) {
        assert!(pair[0].at.distance(pair[1].at) < 1.05);
    }
}

#[test]
fn a_bristle_stroke_starts_the_way_it_goes_and_a_tap_still_paints() {
    let mut harness = painting();
    brush(&mut harness, 5.0, Tip::Bristle);
    // Straight down the front.
    let from = on_screen(&harness, Vec3::new(0.0, -50.0, 80.0));
    let to = on_screen(&harness, Vec3::new(0.0, -50.0, 20.0));
    drag(&mut harness, from, to);
    let dabs = strokes(&harness)[0].dabs.clone();
    assert!(dabs[0].way.dot(Vec3::NEG_Z) > 0.99, "{}", dabs[0].way);
    assert!(dabs[0].at.distance(Vec3::new(0.0, -50.0, 80.0)) < 0.2);
    // Pressed and let go: one dab, one step.
    let at = on_screen(&harness, Vec3::new(-30.0, -50.0, 30.0));
    drag(&mut harness, at, at);
    let all = strokes(&harness);
    assert_eq!(all.len(), 2);
    assert_eq!(all[1].dabs.len(), 1);
    let before = painted_pixels(&harness);
    harness.state_mut().workbench.document_mut().undo().unwrap();
    harness.run();
    assert!(painted_pixels(&harness) < before);
}

#[test]
fn the_brushs_rim_paints_from_beside_the_cube() {
    // Just off the left of the front, whose left side is out of sight.
    let mut harness = painting();
    brush(&mut harness, 10.0, Tip::Round);
    let out = |z: f32| Vec3::new(-54.0, -50.0, z);
    let (from, to) = (
        on_screen(&harness, out(30.0)),
        on_screen(&harness, out(70.0)),
    );
    drag(&mut harness, from, to);
    let dabs = strokes(&harness)[0].dabs.clone();
    assert!(dabs.len() > 15, "{}", dabs.len());
    for dab in &dabs {
        // The middle stays beside the front, on its flat carried on.
        assert!((dab.at.x + 54.0).abs() < 0.3, "{}", dab.at);
        assert!((dab.at.y + 50.0).abs() < 0.1, "{}", dab.at);
    }
    assert!(painted_pixels(&harness) > 500);
    // Farther off than the brush reaches: nothing.
    let mut harness = painting();
    brush(&mut harness, 10.0, Tip::Round);
    let away = Vec3::new(-75.0, -50.0, 50.0);
    let at = on_screen(&harness, away);
    drag(&mut harness, at, at);
    assert_eq!(painted_pixels(&harness), 0);
}

#[test]
fn mirrored_dabs_go_the_mirrored_way_and_share_a_number() {
    let mut harness = painting();
    brush(&mut harness, 4.0, Tip::Spatter);
    harness.state_mut().workbench.attributes.brush.mirror_on = true;
    let from = on_screen(&harness, Vec3::new(10.0, -50.0, 40.0));
    let to = on_screen(&harness, Vec3::new(40.0, -50.0, 60.0));
    drag(&mut harness, from, to);
    let stroke = strokes(&harness)[0].clone();
    assert!(stroke.dabs.len() > 40);
    for pair in stroke.dabs.chunks_exact(2) {
        let (a, b) = (pair[0], pair[1]);
        assert!(!a.mirrored && b.mirrored);
        let across = Vec3::new(-1.0, 1.0, 1.0);
        assert!(b.at.distance(a.at * across) < 0.05, "{} {}", a.at, b.at);
        assert!(b.way.distance(a.way * across) < 1e-3);
    }
    let seeds: Vec<u32> = stroke.seeds().collect();
    assert_eq!(seeds[..6], [0, 0, 1, 1, 2, 2]);
    // The two halves of the front are painted alike.
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default").unwrap();
    let image = set.layers.last().unwrap().image().unwrap();
    let surface = paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let at = |x: f32, z: f32| {
        let (d, i) = surface
            .hit(Vec3::new(x, -200.0, z), Vec3::Y)
            .expect("the front");
        let t = &surface.triangles()[i];
        let (_, w) = paint::surface::closest_on_triangle(Vec3::new(x, -200.0 + d, z), &t.points);
        let uv = t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
        let size = image.size() as f32;
        image.pixel((uv.x * size) as u32, ((1.0 - uv.y) * size) as u32)[3]
    };
    let (mut painted, mut off) = (0, 0);
    for n in 0..4000 {
        let (x, z) = (8.0 + (n % 80) as f32 * 0.45, 36.0 + (n / 80) as f32 * 0.55);
        let (a, b) = (at(x, z), at(-x, z));
        painted += u32::from(a > 0 || b > 0);
        off += u32::from(a.abs_diff(b) > 128);
    }
    assert!(
        painted > 500 && off * 100 < painted * 8,
        "{off} of {painted}"
    );
}

#[test]
fn the_ring_lies_where_the_paint_will_land() {
    let mut harness = painting();
    brush(&mut harness, 12.0, Tip::Round);
    let middle = Vec3::new(50.0, 0.0, 50.0);
    let at = on_screen(&harness, middle);
    hover(&mut harness, at);
    let ring = |h: &H| h.state().workbench.viewport.paint_ring().cloned();
    let shown = ring(&harness).expect("a ring on the side");
    assert_eq!(shown.edge.len(), 1);
    for p in &shown.edge[0] {
        assert!((p.distance(middle) - 12.0).abs() < 0.4, "{p}");
        assert!((p.x - 50.0).abs() < 0.01);
    }
    assert!(!shown.core.is_empty() && !shown.beside);
    // Mirror painting shows the other side's, out of sight.
    harness.state_mut().workbench.attributes.brush.mirror_on = true;
    harness.run();
    let other = ring(&harness).unwrap().mirrored;
    assert!(!other.is_empty());
    assert!(other.iter().flatten().all(|p| (p.x + 50.0).abs() < 0.01));
    // Beside the shape, where the rim will paint.
    let beside = on_screen(&harness, Vec3::new(-54.0, -50.0, 50.0));
    hover(&mut harness, beside);
    let shown = ring(&harness).unwrap();
    assert!(shown.beside);
    assert!(shown.edge.iter().flatten().all(|p| p.x >= -50.01));
    // From the camera, a circle on screen as before; and none off the
    // shape.
    let settings = &mut harness.state_mut().workbench.attributes.brush;
    settings.brush.alignment = Alignment::Camera;
    hover(&mut harness, at);
    assert_eq!(ring(&harness), None);
    harness
        .state_mut()
        .workbench
        .attributes
        .brush
        .brush
        .alignment = Alignment::Wrap;
    let away = on_screen(&harness, Vec3::new(-90.0, -50.0, 90.0));
    hover(&mut harness, away);
    assert_eq!(ring(&harness), None);
}

/// On a dense shape the ring is worked out away from the interface: the
/// frame before it is there shows the last one, moved along with the mouse.
#[test]
fn the_ring_on_a_dense_shape_is_the_same_and_holds_nothing_up() {
    let ring_on = |sides: u32, as_the_app_does: bool| {
        let mut harness = painting();
        let doc = harness.state_mut().workbench.document_mut();
        let cube = doc.scene().walk()[0].0;
        doc.execute(scene::Command::Delete(vec![cube])).unwrap();
        let ball = mesh::Primitive::Sphere(mesh::SphereParams {
            radius: 50.0,
            sides,
            rings: sides / 2,
        });
        doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(ball)))
            .unwrap();
        brush(&mut harness, 14.0, Tip::Round);
        harness.state_mut().workbench.brushing.trial.as_the_app_does = as_the_app_does;
        let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
        harness.event(egui::Event::PointerMoved(at));
        harness.step();
        for _ in 0..200 {
            if harness.state().workbench.viewport.paint_ring().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            harness.step();
        }
        // Nothing left to do: the window rests.
        harness.run();
        let ring = harness.state().workbench.viewport.paint_ring().cloned();
        (harness, ring.expect("a ring on the ball"))
    };
    let round = |ring: &crate::viewport::PaintRing| {
        let points = ring.edge.iter().flatten();
        let far: Vec<f32> = points.map(|p| p.distance(ring.middle)).collect();
        assert!(far.len() > 30, "{}", far.len());
        far.iter().sum::<f32>() / far.len() as f32
    };
    let (_, coarse) = ring_on(48, false);
    let (_, waited) = ring_on(160, false);
    let (mut harness, dense) = ring_on(160, true);
    assert_eq!(dense, waited);
    assert!((round(&dense) - round(&coarse)).abs() < 0.3);
    // Off the shape there is none, and nothing is on its way.
    let away = on_screen(&harness, Vec3::new(-90.0, -50.0, 90.0));
    hover(&mut harness, away);
    harness.run();
    assert!(harness.state().workbench.viewport.paint_ring().is_none());
}

#[test]
fn vertex_colours_are_painted_along_the_surface() {
    use crate::attributes::PaintOn;
    // From near the front's top right corner, the corner behind it is 101
    // away straight through the cube and 110 along the surface.
    let far_corner_painted = |radius: f32| {
        let mut harness = super::paint_layers_tests::painting_the_cube();
        brush(&mut harness, radius, Tip::Round);
        let settings = &mut harness.state_mut().workbench.attributes.brush;
        settings.paint_on = PaintOn::VertexColours;
        settings.brush.color = [255, 0, 0, 255];
        settings.brush.hardness = 1.0;
        harness.run();
        let at = on_screen(&harness, Vec3::new(40.0, -50.0, 90.0));
        drag(&mut harness, at, at);
        let doc = harness.state().workbench.document();
        let id = doc.scene().walk()[0].0;
        let mesh = doc.scene().evaluated(id).unwrap().mesh;
        let mut painted = Vec::new();
        for (face, list) in mesh.faces() {
            for point in list {
                if mesh::colours::colour_at(&mesh, face, *point).is_some_and(|c| c[1] < 128) {
                    painted.push(mesh.position(*point).unwrap());
                }
            }
        }
        let has = |p: Vec3| painted.iter().any(|q| q.distance(p) < 1e-3);
        assert!(
            has(Vec3::new(50.0, -50.0, 100.0)),
            "the near corner: {painted:?}"
        );
        has(Vec3::new(50.0, 50.0, 100.0))
    };
    assert!(!far_corner_painted(105.0));
    assert!(far_corner_painted(115.0));
}
