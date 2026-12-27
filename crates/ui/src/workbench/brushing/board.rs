//! The flat a line or a shape is drawn on
//! ([decision 0350](../../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! the view it was drawn in, or the texture. A shape stays on the model
//! where it was drawn while the view is turned, moved or zoomed: its flat
//! then stands in the world, as far from its own camera as the model was,
//! and every place on it is seen from the new view.

use crate::components::ViewPointer;
use crate::uv_editor::brushing::UvPointer;
use glam::{Vec2, Vec3};

/// Where the pointer is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Pointed {
    /// In a 3D view.
    View(ViewPointer),
    /// In the UV Editor.
    Texture(UvPointer),
}

/// A flat to draw on. Places on it go across and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Board {
    /// A 3D view, `depth` from its camera along its look; in screen points.
    View {
        camera: tools::Camera,
        size: Vec2,
        depth: f32,
    },
    /// The texture, in texture widths, down from the top.
    Texture,
}

/// Where a flat's place is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Shown {
    /// In the 3D views, at this place in the world.
    World(Vec3),
    /// In the UV Editor, at this place on the texture.
    Uv(Vec2),
}

impl Board {
    /// The place on it under the pointer; `None` when the pointer is over
    /// the other editor, or looks along it.
    pub(super) fn place(&self, pointed: &Pointed) -> Option<Vec2> {
        match (self, pointed) {
            (
                Board::View {
                    camera,
                    size,
                    depth,
                },
                Pointed::View(p),
            ) => {
                if *camera == p.camera && *size == p.size {
                    return Some(p.at);
                }
                let forward = camera.forward();
                let ray = p.camera.ray_through(p.at, p.size);
                let facing = ray.direction.dot(forward);
                // (From the side it is a line: no telling where on it.)
                if facing.abs() < 0.05 {
                    return None;
                }
                let on = camera.position + forward * *depth;
                let far = (on - ray.origin).dot(forward) / facing;
                camera.project(ray.origin + ray.direction * far, *size)
            }
            (Board::Texture, Pointed::Texture(p)) => Some(Vec2::new(p.uv.x, 1.0 - p.uv.y)),
            _ => None,
        }
    }

    /// Where a place on it is shown.
    pub(super) fn shown(&self, place: Vec2) -> Shown {
        match self {
            Board::View {
                camera,
                size,
                depth,
            } => {
                let forward = camera.forward();
                let ray = camera.ray_through(place, *size);
                let on = camera.position + forward * *depth;
                let far =
                    (on - ray.origin).dot(forward) / ray.direction.dot(forward).max(1e-6);
                Shown::World(ray.origin + ray.direction * far)
            }
            Board::Texture => Shown::Uv(Vec2::new(place.x, 1.0 - place.y)),
        }
    }

    /// Where a place on it lies in the pointer's view, in points; `None` in
    /// the other editor, or behind the camera.
    pub(super) fn on_screen(&self, place: Vec2, pointed: &Pointed) -> Option<Vec2> {
        match (self.shown(place), pointed) {
            (Shown::World(at), Pointed::View(p)) => p.camera.project(at, p.size),
            (Shown::Uv(uv), Pointed::Texture(p)) => {
                Some(Vec2::new(uv.x, -uv.y) * p.zoom)
            }
            _ => None,
        }
    }

    /// Where the pointer is in its own view, as [`Self::on_screen`] has it.
    pub(super) fn pointer_at(pointed: &Pointed) -> Vec2 {
        match pointed {
            Pointed::View(p) => p.at,
            Pointed::Texture(p) => Vec2::new(p.uv.x, -p.uv.y) * p.zoom,
        }
    }

    /// How many points of the pointer's view one of its units is, near
    /// `place`.
    pub(super) fn scale(&self, place: Vec2, pointed: &Pointed) -> f32 {
        let step = match self {
            Board::View { .. } => 1.0,
            Board::Texture => 0.01,
        };
        let at = |by: Vec2| self.on_screen(place + by * step, pointed);
        let Some(here) = at(Vec2::ZERO) else {
            return 1.0;
        };
        let far = |by: Vec2| at(by).map_or(0.0, |p| p.distance(here) / step);
        let scale = far(Vec2::X).max(far(Vec2::Y));
        if scale.is_finite() && scale > 1e-6 {
            scale
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pointer(camera: tools::Camera, at: Vec2) -> Pointed {
        Pointed::View(ViewPointer {
            camera,
            size: Vec2::new(640.0, 480.0),
            at,
        })
    }

    #[test]
    fn a_place_is_the_same_one_from_another_view() {
        let first = tools::Camera::default();
        let mut turned = first;
        turned.yaw += 0.3;
        turned.position += Vec3::new(40.0, -25.0, 12.0);
        for ortho in [None, Some(300.0)] {
            let camera = tools::Camera {
                ortho_height: ortho,
                ..first
            };
            let board = Board::View {
                camera,
                size: Vec2::new(500.0, 400.0),
                depth: 420.0,
            };
            for place in [Vec2::new(250.0, 200.0), Vec2::new(90.0, 310.0)] {
                let at = board.on_screen(place, &pointer(turned, Vec2::ZERO)).unwrap();
                let back = board.place(&pointer(turned, at)).unwrap();
                assert!(back.distance(place) < 0.05, "{place} {back}");
                // Closer by, more points of the view to one of its own.
                let near = tools::Camera {
                    position: camera.position + camera.forward() * 210.0,
                    ortho_height: ortho.map(|h| h * 0.5),
                    ..camera
                };
                let scale = |c| board.scale(place, &pointer(c, Vec2::ZERO));
                assert!((scale(near) / scale(camera) - 2.0).abs() < 0.1);
            }
        }
    }

    #[test]
    fn the_texture_is_a_flat_of_its_own() {
        let p = UvPointer {
            uv: Vec2::new(0.25, 0.75),
            zoom: 400.0,
        };
        let there = Pointed::Texture(p);
        let place = Board::Texture.place(&there).unwrap();
        assert_eq!(place, Vec2::new(0.25, 0.25));
        assert_eq!(Board::Texture.shown(place), Shown::Uv(p.uv));
        let at = Board::Texture.on_screen(place, &there).unwrap();
        assert_eq!(at, Board::pointer_at(&there));
        assert!((Board::Texture.scale(place, &there) - 400.0).abs() < 0.1);
        let view = pointer(tools::Camera::default(), Vec2::ZERO);
        assert_eq!(Board::Texture.place(&view), None);
        assert_eq!(Board::Texture.on_screen(place, &view), None);
    }
}
