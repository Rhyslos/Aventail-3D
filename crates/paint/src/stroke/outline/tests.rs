use super::super::tests::{side_view, sized_on};
use super::*;
use crate::{Alignment, Brush, Laying, PaintSurface, Target};
use glam::Mat4;
use mesh::PrimitiveKind;

fn outline(kind: PrimitiveKind, degrees: f32, at: Vec3, radius: f32, by: Alignment) -> Outline {
    let surface = PaintSurface::of(&kind.standard().mesh());
    let view = side_view(degrees);
    let job = DabJob {
        target: Target {
            surface: &surface,
            slots: &[0],
            model: Mat4::IDENTITY,
            view: &view,
            depth: None,
        },
        brush: Brush {
            alignment: by,
            hardness: 0.5,
            ..Brush::default()
        },
        dab: sized_on(&view, at, radius),
        laying: Laying::Along,
    };
    Outline::of(&job, 1024, false, None)
}

/// How long `lines` are together.
fn length(lines: &[Vec<Vec3>]) -> f32 {
    lines
        .iter()
        .flat_map(|l| l.windows(2).map(|p| p[0].distance(p[1])))
        .sum()
}

#[test]
fn on_a_flat_side_it_is_one_closed_circle_whatever_the_angle() {
    let middle = Vec3::new(0.0, -50.0, 50.0);
    for degrees in [0.0, 45.0, 80.0] {
        for by in [Alignment::Wrap, Alignment::Planar, Alignment::Uv] {
            let out = outline(PrimitiveKind::Cube, degrees, middle, 12.0, by);
            assert_eq!(out.edge.len(), 1, "{by:?} at {degrees}");
            assert_eq!(out.edge[0].first(), out.edge[0].last());
            for p in &out.edge[0] {
                assert!((p.distance(middle) - 12.0).abs() < 0.1, "{by:?}: {p}");
            }
            for p in out.core.iter().flatten() {
                assert!((p.distance(middle) - 6.0).abs() < 0.1, "{by:?}: {p}");
            }
        }
    }
}

#[test]
fn it_bends_round_an_edge_and_stops_where_the_camera_sees_no_more() {
    let near_edge = Vec3::new(44.0, -50.0, 50.0);
    // Both sides in view: 6 to the edge, 10 round it.
    let both = outline(PrimitiveKind::Cube, 35.0, near_edge, 16.0, Alignment::Wrap);
    assert_eq!(both.edge.len(), 1);
    let farthest = |o: &Outline| o.edge.iter().flatten().map(|p| p.y).fold(-50.0, f32::max);
    assert!((farthest(&both) - -40.0).abs() < 0.1, "{}", farthest(&both));
    assert!((length(&both.edge) / (std::f32::consts::TAU * 16.0) - 1.0).abs() < 0.01);
    // From straight in front the side is out of sight.
    let front = outline(PrimitiveKind::Cube, 0.0, near_edge, 16.0, Alignment::Wrap);
    assert!((farthest(&front) - -50.0).abs() < 1e-3);
}

#[test]
fn on_a_ball_it_follows_the_curve() {
    let surface = PaintSurface::of(&PrimitiveKind::Sphere.standard().mesh());
    let view = side_view(20.0);
    let toward = -view.forward;
    let (d, _) = surface.hit(view.eye, -toward).unwrap();
    let at = view.eye - toward * d;
    let out = outline(PrimitiveKind::Sphere, 20.0, at, 25.0, Alignment::Wrap);
    for line in &out.edge {
        println!(
            "{} long, from {} to {}",
            line.len(),
            line[0],
            line[line.len() - 1]
        );
    }
    assert_eq!(out.edge.len(), 1, "one ring");
    // A circle on a ball is shorter round than on a flat.
    let share = length(&out.edge) / (std::f32::consts::TAU * 25.0);
    assert!((0.85..0.99).contains(&share), "{share}");
}
