//! What an object's live mirror and modifiers need when its placement is
//! made part of its shape ([decision 0089](../../../docs/decisions/0089-apply-transforms.md),
//! [decision 0325](../../../docs/decisions/0325-apply-transforms-keeps-its-promise.md)):
//! applying promises the object looks exactly the same.
//!
//! The shape takes the change, but the mirror and the modifiers work in the
//! shape's own space: a mirror through the pivot, a bevel so many
//! centimetres wide. Each is given the same change where it can take it
//! (the mirror's planes move with the shape, a width grows with the scale),
//! and where it can't (a mirror that would have to lean, a noise that would
//! fall elsewhere) applying is refused, with the reason.

use crate::modifier::ModifierKind;
use crate::object::LiveMirror;
use crate::tree::SceneError;
use glam::{Mat3, Mat4, Vec3};
use words::text;

/// How near to exact counts as exact, for a matrix's numbers.
const CLOSE: f32 = 1e-4;

/// The change an object's own shape is given.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShapeChange {
    /// How much bigger it gets, if by as much every way and without being
    /// turned inside out; `None` for any other stretch.
    even: Option<f32>,
    /// Whether it turns.
    turned: bool,
    /// Whether it moves.
    moved: bool,
    /// Whether the object's pivot stays at the same place on the shape.
    pivot_kept: bool,
}

impl ShapeChange {
    /// Every point of the shape taken through `matrix`, the pivot (as a
    /// place in the shape's space) going from `before` to `after`.
    pub(crate) fn new(matrix: Mat4, before: Vec3, after: Vec3) -> Self {
        let linear = Mat3::from_mat4(matrix);
        let size = linear.x_axis.length();
        let square = (linear.transpose() * linear) * (1.0 / (size * size).max(1e-20));
        let even = linear.determinant() > 0.0 && square.abs_diff_eq(Mat3::IDENTITY, CLOSE);
        Self {
            even: even.then_some(size),
            turned: !(linear * (1.0 / size.max(1e-20))).abs_diff_eq(Mat3::IDENTITY, CLOSE),
            moved: matrix.w_axis.truncate().length() > CLOSE,
            pivot_kept: matrix
                .transform_point3(before)
                .abs_diff_eq(after, 1e-3 * size.max(1.0)),
        }
    }
}

impl LiveMirror {
    /// This mirror on the object, its planes taken through `change` of the
    /// pivot's space with the shape; `None` when they would no longer lie
    /// along the object's axes.
    pub(crate) fn through(self, change: Mat4) -> Option<Self> {
        let back = change.inverse();
        let centre = change.transform_point3(self.centre);
        let mut axes = [false; 3];
        for a in (0..3).filter(|a| self.axes[*a]) {
            let one = |i: usize| std::array::from_fn(|k| k == i);
            let taken = change * mesh::mirror::reflection(one(a), self.centre) * back;
            let b = (0..3).find(|b| {
                let there = mesh::mirror::reflection(one(*b), centre);
                let off = (taken - there).to_cols_array();
                let far = 1.0 + centre.abs().max_element();
                off.iter().all(|x| x.abs() <= CLOSE * far)
            })?;
            axes[b] = true;
        }
        let mirror = Self {
            axes,
            centre,
            ..self
        };
        mirror.is_valid().then_some(mirror)
    }
}

impl ModifierKind {
    /// This modifier for a shape that has been given `change`, so it does to
    /// it what it did, changed alike: its lengths grow with the shape.
    /// `None` when it can't: it would come out differently.
    pub(crate) fn through(&self, change: &ShapeChange) -> Option<Self> {
        // Both follow any change of the shape as it is.
        if matches!(self, Self::Subdivide(_) | Self::Lattice(_)) {
            return Some(self.clone());
        }
        // The rest measure lengths, angles or areas.
        let size = change.even?;
        let mut kind = self.clone();
        let holds = match &mut kind {
            Self::Subdivide(_)
            | Self::Lattice(_)
            | Self::WeightedNormals(_)
            | Self::Quadify(_)
            | Self::Decimate(_)
            | Self::Triangulate(_) => true,
            Self::LiveBevel(o) => {
                o.width *= size;
                true
            }
            Self::Shell(o) => {
                o.thickness *= size;
                true
            }
            Self::Struts(o) => {
                o.thickness *= size;
                true
            }
            Self::WeldByDistance(o) => {
                o.distance *= size;
                true
            }
            // Its grid lies along the shape's axes.
            Self::Remesh(o) => {
                o.voxel_size *= size;
                !change.turned
            }
            Self::Shrinkwrap(s) => {
                use mesh::shrinkwrap::WrapMode::{Nearest, Normals};
                s.options.offset *= size;
                matches!(s.options.mode, Nearest | Normals) || !change.turned
            }
            // The noise goes by where each point is.
            Self::Displace(s) => {
                s.options.strength *= size;
                s.options.scale *= size;
                s.options.falloff *= size;
                !change.turned && !change.moved
            }
            Self::BendTwistTaper(o) => {
                o.centre *= size;
                !change.turned && change.pivot_kept
            }
            Self::BendAlongCurve(s) => {
                s.options.offset *= size;
                !change.turned && change.pivot_kept
            }
            Self::Array(s) => {
                let o = &mut s.options;
                if !o.relative {
                    o.offset *= size;
                    o.spacing *= size;
                }
                o.radius *= size;
                o.merge_distance *= size;
                !change.turned && (change.pivot_kept || !s.reads_pivot())
            }
            Self::Scatter(s) => {
                s.options.spacing *= size;
                s.options.offset *= size;
                !change.turned
            }
        };
        // Past a setting's limits, it would be brought back within them.
        (holds && kind.clamped() == kind).then_some(kind)
    }
}

/// Why applying is refused for an object with `kind`.
pub(crate) fn modifier_refusal(kind: &ModifierKind) -> SceneError {
    SceneError::Apply {
        modifier: Some(kind.name()),
        why: text!(
            "its {} modifier would come out differently: bake it into the shape first (Ctrl + E), \
             or switch it off"
        ),
    }
}

/// Why applying is refused for an object with a live mirror.
pub(crate) fn mirror_refusal() -> SceneError {
    SceneError::Apply {
        modifier: None,
        why: text!(
            "its live mirror lies along its own axes and can't turn or lean with the shape: use \
             Apply mirror first, or apply only its position or scale"
        ),
    }
}

/// Why applying is refused for an object with instances.
pub(crate) fn instance_refusal() -> SceneError {
    SceneError::Apply {
        modifier: None,
        why: text!(
            "its instances would have to lean to stay as they are: bake them into shapes of \
             their own first, or apply only its position"
        ),
    }
}
