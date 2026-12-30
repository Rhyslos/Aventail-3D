//! The letters X, Y and Z on the scene's own axes ([decision 0372](../../../../docs/decisions/0372-marks-seen-on-any-model.md)):
//! the red and blue lines on the ground and the green one going up are
//! told apart by their colour alone, which is no help to somebody who
//! can't see those colours apart.
//!
//! Each letter sits on its axis's positive half, where the line leaves the
//! view or fades out, so it says which way is plus as well, and it stays
//! at the rim of the view, away from what is worked on.

use crate::marks::{self, Marks};
use crate::theme::tint;
use egui::{Rect, Ui, vec2};
use glam::{Vec2, Vec3};
use scene::Bounds;
use tools::Camera;

/// Room between a letter and the view's sides, in points; more at the
/// top, where the view's name is.
const ROOM: f32 = 14.0;
const TOP: f32 = 40.0;
/// The corner at the bottom left that the view dice and the grid's
/// spacing take up.
const DICE: egui::Vec2 = vec2(130.0, 116.0);
/// A shorter piece of an axis than this gets no letter: one looks along
/// it.
const SHORTEST: f32 = 60.0;
/// Where the axes on the ground end (they are drawn as far as the grid),
/// and the one going up.
const FURTHEST: f32 = 10_000.0;

/// How far along its axis, from the middle of the world, axis `axis`
/// still shows in a perspective view from `eye`: they fade out as the
/// grid does.
fn faded_from(axis: usize, eye: Vec3) -> f32 {
    if axis == 2 {
        return FURTHEST;
    }
    // Half faded, by the shader's `ground_fade`.
    let reach = (eye.z.abs() * 6.0).max(2000.0) * 0.65;
    (reach + eye[axis]).min(FURTHEST)
}

/// Where the letter of axis `axis` goes in a view of `size` seen through
/// `camera`, if it shows: the furthest point along it that is in view.
/// `scene` is what is shown, all of it: a letter behind it is left out.
fn place(axis: usize, camera: &Camera, size: Vec2, scene: Option<Bounds>) -> Option<Vec2> {
    let way = Vec3::AXES[axis];
    let end = if camera.is_flat() {
        FURTHEST
    } else {
        faded_from(axis, camera.position)
    };
    let shown = |t: f32| {
        let at = camera.project(way * t, size)?;
        let inside = at.x >= ROOM && at.x <= size.x - ROOM && at.y >= TOP && at.y <= size.y - ROOM;
        let on_dice = at.x < DICE.x && at.y > size.y - DICE.y;
        (inside && !on_dice).then_some(at)
    };
    // Further and further out, by a tenth each time.
    let mut last = None;
    let mut t = 1.0;
    while t < end {
        if shown(t).is_some() {
            last = Some(t);
        }
        t *= 1.1;
    }
    // Then exactly where it ends.
    let (mut near, mut far) = (last?, (last? * 1.1).min(end));
    for _ in 0..12 {
        let middle = (near + far) * 0.5;
        if shown(middle).is_some() {
            near = middle;
        } else {
            far = middle;
        }
    }
    let at = shown(near)?;
    // Seen end on, the axis is no line to put a letter on.
    let along = camera.project(way * near * 0.5, size);
    if along.is_none_or(|half| half.distance(at) < SHORTEST * 0.5) {
        return None;
    }
    let behind = scene.is_some_and(|scene| hides(scene, camera, way * near, at, size));
    (!behind).then_some(at)
}

/// Whether the box round `scene` lies between `camera` and `point`, seen
/// `at` in a view of `size`.
fn hides(scene: Bounds, camera: &Camera, point: Vec3, at: Vec2, size: Vec2) -> bool {
    let ray = camera.ray_through(at, size);
    let (mut enter, mut leave) = (0.0_f32, (point - ray.origin).length());
    for i in 0..3 {
        let slope = 1.0 / ray.direction[i];
        let a = (scene.min[i] - ray.origin[i]) * slope;
        let b = (scene.max[i] - ray.origin[i]) * slope;
        if a.is_nan() || b.is_nan() {
            continue;
        }
        enter = enter.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    enter < leave * 0.999
}

/// Draws them over the view at `rect` seen through `camera`, which shows
/// `scene`. Near the middle of the `gizmo`, which has letters of its own,
/// there are none.
pub(super) fn paint(
    ui: &Ui,
    rect: Rect,
    camera: &Camera,
    scene: Option<Bounds>,
    gizmo: Option<Vec3>,
) {
    let size = Vec2::new(rect.width(), rect.height());
    let gizmo = gizmo.and_then(|at| camera.project(at, size));
    let near = |at: Vec2| gizmo.is_some_and(|g| g.distance(at) < tools::gizmo::GIZMO_SIZE * 2.6);
    let mut marks = Marks::new(ui.ctx());
    for axis in 0..3 {
        if let Some(at) = place(axis, camera, size, scene).filter(|at| !near(*at)) {
            let at = rect.min + vec2(at.x, at.y);
            marks.letter(at, marks::AXES[axis], tint::AXES[axis]);
        }
    }
    marks.paint(&ui.painter_at(rect));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Vec2 = Vec2::new(1000.0, 700.0);

    #[test]
    fn each_axis_has_its_letter_at_the_rim_of_the_view() {
        let camera = Camera::looking_at(Vec3::new(400.0, -500.0, 300.0), Vec3::ZERO);
        let middle = camera.project(Vec3::ZERO, SIZE).expect("in view");
        for axis in 0..3 {
            let at = place(axis, &camera, SIZE, None).expect("in view");
            assert!(at.distance(middle) > 150.0, "{axis}: {at}");
            // On the axis, on its positive side.
            let near = camera.project(Vec3::AXES[axis] * 10.0, SIZE).expect("near");
            let (line, way) = ((near - middle).normalize(), (at - middle).normalize());
            assert!(line.dot(way) > 0.999, "{axis}: {line} {way}");
        }
    }

    #[test]
    fn an_axis_seen_end_on_or_out_of_view_has_none() {
        let from_above = Camera {
            ortho_height: Some(500.0),
            ..Camera::looking_at(Vec3::new(0.0, -0.01, 1000.0), Vec3::ZERO)
        };
        assert!(place(0, &from_above, SIZE, None).is_some());
        assert!(place(1, &from_above, SIZE, None).is_some());
        assert_eq!(place(2, &from_above, SIZE, None), None);
        let away = Camera::looking_at(Vec3::new(0.0, -500.0, 100.0), Vec3::new(0.0, -900.0, 100.0));
        assert_eq!(place(0, &away, SIZE, None), None);
    }

    #[test]
    fn the_letters_move_evenly_and_never_onto_the_dice() {
        let mut last: [Option<Vec2>; 3] = [None; 3];
        for step in 0..720 {
            let turn = (step as f32 * 0.5).to_radians();
            let eye = Vec3::new(turn.cos() * 600.0, turn.sin() * 600.0, 250.0);
            let camera = Camera::looking_at(eye, Vec3::ZERO);
            for (axis, last) in last.iter_mut().enumerate() {
                let now = place(axis, &camera, SIZE, None);
                if let Some(at) = now {
                    assert!(
                        !(at.x < DICE.x - 1.0 && at.y > SIZE.y - DICE.y + 1.0),
                        "{at}"
                    );
                    assert!(at.is_finite());
                }
                *last = now;
            }
        }
    }

    #[test]
    fn a_letter_behind_the_model_is_left_out() {
        let camera = Camera::looking_at(Vec3::new(0.0, -300.0, 50.0), Vec3::new(0.0, 0.0, 50.0));
        // All of the view, from close by.
        let wall = Bounds {
            min: Vec3::new(-500.0, -200.0, -500.0),
            max: Vec3::new(500.0, -100.0, 500.0),
        };
        for axis in 0..3 {
            assert_eq!(place(axis, &camera, SIZE, Some(wall)), None);
        }
        let small = Bounds {
            min: Vec3::splat(-10.0),
            max: Vec3::splat(10.0),
        };
        assert!(place(0, &camera, SIZE, Some(small)).is_some());
    }
}
