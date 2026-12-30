//! Geometry as the GPU reads it: coloured lines, the overlay's sprites,
//! and the fixed pieces every viewport shows (the ground axes).

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// One end of a line, as the line shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct LineVertex {
    /// Position in centimetres.
    pub position: [f32; 3],
    /// Linear-space colour with alpha.
    pub color: [f32; 4],
}

impl LineVertex {
    /// Vertex layout for the line pipeline.
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
    };

    /// The same list read a line at a time, two records each: one end and
    /// its colour, and the other end.
    pub(crate) const PAIR_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: 2 * std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4, 2 => Float32x3],
    };
}

/// One overlay sprite: a point drawn as a small dot, or a thick line, both
/// a fixed number of pixels wide whatever the distance (see [`Overlay`]).
/// The GPU makes its six corners (two triangles), so each costs one record.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct Sprite {
    /// The point, or the line's first end, in the world (centimetres).
    pub a: [f32; 3],
    /// The line's other end; the same as `a` for a point.
    pub b: [f32; 3],
    /// Width in pixels.
    pub width: f32,
    /// Linear-space colour with alpha.
    pub color: [f32; 4],
    /// How far its dark rim reaches past it all round, in pixels; 0 for
    /// none.
    pub rim: f32,
}

/// How a line or a dot over the model looks: the one shared *mark*
/// ([decision 0372](../../../docs/decisions/0372-marks-seen-on-any-model.md)).
/// Whatever else tells marks apart (a kind of line, say) belongs here.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mark {
    /// Width in pixels.
    pub width: f32,
    /// Linear-space colour with alpha.
    pub color: [f32; 4],
    /// How far its dark rim reaches past it, in pixels; 0 for none. How
    /// dark rims are is the frame's ([`crate::Rims::light_left`]).
    pub rim: f32,
}

impl Mark {
    /// The sprite from `a` to `b` that looks like this.
    fn sprite(&self, a: Vec3, b: Vec3) -> Sprite {
        Sprite {
            a: a.to_array(),
            b: b.to_array(),
            width: self.width,
            color: self.color,
            rim: self.rim,
        }
    }
}

impl Sprite {
    /// Layout for the sprite pipeline: one record per sprite.
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Sprite>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3,
            1 => Float32x3,
            2 => Float32,
            3 => Float32x4,
            4 => Float32
        ],
    };
}

/// What the Points, Edges and Polygons modes draw over the scene: points
/// as small squares, lines a few pixels thick, and see-through tinted
/// triangles. Kept apart from the objects' meshes so moving the mouse
/// only rebuilds this small layer. Everything stays hidden behind surfaces in
/// front of it, except the lines in [`Overlay::on_top`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overlay {
    /// Points and thick lines.
    pub sprites: Vec<Sprite>,
    /// Thick lines drawn over everything, never hidden behind surfaces
    /// (decision 0158: a deformer's axis runs through its shape).
    pub on_top: Vec<Sprite>,
    /// See-through triangles laid on faces.
    pub tints: Vec<LineVertex>,
}

impl Overlay {
    /// Adds a point at `at`, drawn as a dot `size` pixels across.
    pub fn point(&mut self, at: Vec3, size: f32, color: [f32; 4]) {
        self.dot(at, &plain(size, color));
    }

    /// Adds a dot at `at` that looks like `mark`.
    pub fn dot(&mut self, at: Vec3, mark: &Mark) {
        self.sprites.push(mark.sprite(at, at));
    }

    /// Adds a line from `a` to `b` that looks like `mark`. A line with no
    /// length is drawn as a dot.
    pub fn stroke(&mut self, [a, b]: [Vec3; 2], mark: &Mark) {
        self.sprites.push(mark.sprite(a, b));
    }

    /// The same, drawn over everything: never hidden behind a surface.
    pub fn stroke_on_top(&mut self, [a, b]: [Vec3; 2], mark: &Mark) {
        self.on_top.push(mark.sprite(a, b));
    }

    /// Adds a line from `a` to `b`, `width` pixels thick. A line with no
    /// length is drawn as a point.
    pub fn line(&mut self, a: Vec3, b: Vec3, width: f32, color: [f32; 4]) {
        self.stroke([a, b], &plain(width, color));
    }

    /// Adds a line from `a` to `b`, `width` pixels thick, drawn over
    /// everything: never hidden behind a surface.
    pub fn line_on_top(&mut self, a: Vec3, b: Vec3, width: f32, color: [f32; 4]) {
        self.stroke_on_top([a, b], &plain(width, color));
    }

    /// Adds a see-through triangle.
    pub fn triangle(&mut self, corners: [Vec3; 3], color: [f32; 4]) {
        for c in corners {
            self.tints.push(LineVertex {
                position: c.to_array(),
                color,
            });
        }
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty() && self.tints.is_empty() && self.on_top.is_empty()
    }
}

/// A mark without a rim.
fn plain(width: f32, color: [f32; 4]) -> Mark {
    Mark {
        width,
        color,
        rim: 0.0,
    }
}

/// The X axis on the ground, in red (linear space, partly see-through so it
/// stays calm, as in the mockups).
pub const X_AXIS_COLOR: [f32; 4] = [0.80, 0.12, 0.10, 0.55];
/// The Y axis on the ground, in blue.
pub const Y_AXIS_COLOR: [f32; 4] = [0.10, 0.32, 0.85, 0.55];
/// The Z axis, straight up from the origin, in green.
pub const Z_AXIS_COLOR: [f32; 4] = [0.18, 0.62, 0.10, 0.6];
/// How high the Z axis line reaches, in centimetres (100 m: it reads as
/// endless from any normal view).
pub const Z_AXIS_HEIGHT: f32 = 10_000.0;
/// Colour of objects' edges, linear space: a faint white line.
pub const EDGE_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 0.10];

fn line(from: Vec3, to: Vec3, color: [f32; 4]) -> [LineVertex; 2] {
    [
        LineVertex {
            position: from.to_array(),
            color,
        },
        LineVertex {
            position: to.to_array(),
            color,
        },
    ]
}

/// Length of each piece the ground axes are drawn in, in centimetres.
///
/// One long line from one side of the grid to the other often passes
/// behind the camera, and some graphics drivers then drop it entirely;
/// short pieces are always drawn, and fade smoothly with distance.
pub const AXIS_SEGMENT: f32 = 100.0;

/// The X and Y axes through the origin on the ground, reaching
/// `half_extent` each way, and the Z axis straight up from the origin to
/// [`Z_AXIS_HEIGHT`], as a line list of short pieces.
pub fn ground_axes(half_extent: f32) -> Vec<LineVertex> {
    let pieces = (half_extent / AXIS_SEGMENT).ceil().max(1.0) as i32;
    let mut lines = Vec::with_capacity(pieces as usize * 8);
    for i in -pieces..pieces {
        let a = (i as f32 * AXIS_SEGMENT).max(-half_extent);
        let b = ((i + 1) as f32 * AXIS_SEGMENT).min(half_extent);
        lines.extend(line(
            Vec3::new(a, 0.0, 0.0),
            Vec3::new(b, 0.0, 0.0),
            X_AXIS_COLOR,
        ));
        lines.extend(line(
            Vec3::new(0.0, a, 0.0),
            Vec3::new(0.0, b, 0.0),
            Y_AXIS_COLOR,
        ));
    }
    let up = (Z_AXIS_HEIGHT / AXIS_SEGMENT).ceil() as i32;
    for i in 0..up {
        let a = i as f32 * AXIS_SEGMENT;
        let b = ((i + 1) as f32 * AXIS_SEGMENT).min(Z_AXIS_HEIGHT);
        lines.extend(line(
            Vec3::new(0.0, 0.0, a),
            Vec3::new(0.0, 0.0, b),
            Z_AXIS_COLOR,
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_layouts_match_the_shader() {
        assert_eq!(std::mem::size_of::<LineVertex>(), 28);
        assert_eq!(LineVertex::LAYOUT.attributes[1].offset, 12);
    }

    #[test]
    fn the_axes_lie_on_the_ground_in_short_pieces() {
        let axes = ground_axes(500.0);
        assert!(
            axes.iter()
                .filter(|v| v.color != Z_AXIS_COLOR)
                .all(|v| v.position[2] == 0.0)
        );
        for pair in axes.chunks(2) {
            let a = Vec3::from_array(pair[0].position);
            let b = Vec3::from_array(pair[1].position);
            assert!((a - b).length() <= AXIS_SEGMENT + 1e-3);
        }
        let reach = |color: [f32; 4], axis: usize| {
            let values: Vec<f32> = axes
                .iter()
                .filter(|v| v.color == color)
                .map(|v| v.position[axis])
                .collect();
            let min = values.iter().cloned().fold(f32::MAX, f32::min);
            let max = values.iter().cloned().fold(f32::MIN, f32::max);
            (min, max)
        };
        assert_eq!(reach(X_AXIS_COLOR, 0), (-500.0, 500.0));
        assert_eq!(reach(Y_AXIS_COLOR, 1), (-500.0, 500.0));
        assert_eq!(reach(Z_AXIS_COLOR, 2), (0.0, Z_AXIS_HEIGHT));
    }

    #[test]
    fn the_z_axis_stands_straight_up_from_the_origin() {
        let z: Vec<_> = ground_axes(500.0)
            .into_iter()
            .filter(|v| v.color == Z_AXIS_COLOR)
            .collect();
        assert!(!z.is_empty());
        assert!(
            z.iter()
                .all(|v| v.position[0] == 0.0 && v.position[1] == 0.0)
        );
        assert!(
            z.iter().all(|v| v.position[2] >= 0.0),
            "nothing below ground"
        );
    }

    #[test]
    fn overlay_points_and_lines_are_one_record_each() {
        let mut overlay = Overlay::default();
        assert!(overlay.is_empty());
        overlay.point(Vec3::ZERO, 6.0, [1.0; 4]);
        overlay.line(Vec3::ZERO, Vec3::X, 3.0, [1.0; 4]);
        assert_eq!(overlay.sprites.len(), 2);
        assert_eq!(overlay.sprites[0].a, overlay.sprites[0].b, "a point");
        assert_ne!(overlay.sprites[1].a, overlay.sprites[1].b, "a line");
        // A line with no length is drawn as a point.
        overlay.line(Vec3::Y, Vec3::Y, 3.0, [1.0; 4]);
        assert_eq!(overlay.sprites.len(), 3);
        assert_eq!(overlay.sprites[2].a, overlay.sprites[2].b);
        overlay.triangle([Vec3::ZERO, Vec3::X, Vec3::Y], [1.0; 4]);
        assert_eq!(overlay.tints.len(), 3);
        assert_eq!(std::mem::size_of::<Sprite>(), 48);
        assert_eq!(Sprite::LAYOUT.attributes[3].offset, 28);
        assert_eq!(Sprite::LAYOUT.attributes[4].offset, 44);
        // Only what is asked for has a rim.
        assert!(overlay.sprites.iter().all(|s| s.rim == 0.0));
        let mark = Mark {
            width: 2.0,
            color: [1.0; 4],
            rim: 1.5,
        };
        overlay.stroke_on_top([Vec3::ZERO, Vec3::X], &mark);
        assert_eq!((overlay.on_top[0].rim, overlay.on_top[0].width), (1.5, 2.0));
    }
}
