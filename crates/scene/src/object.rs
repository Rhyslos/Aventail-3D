//! Objects: what the scene is made of.

use crate::stack::Stack;
use glam::{DMat3, DVec3, DVec4, Mat4, Vec3};
use mesh::{Bounds, Mesh, Primitive};
use std::sync::Arc;
use words::{tr, trf};

/// An object's identity. Stable for the object's whole life, never reused
/// for another object (even after it is deleted), and handed out in order,
/// so replaying the same edits gives the same ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ObjectId(pub(crate) u64);

impl ObjectId {
    /// The id as a number, for labels, debugging and saving.
    pub fn get(self) -> u64 {
        self.0
    }

    /// The id with this number, as saved earlier. Only for rebuilding a
    /// saved scene ([`crate::Scene::from_objects`]); new objects get their
    /// ids from the scene.
    pub const fn from_raw(number: u64) -> Self {
        Self(number)
    }
}

impl std::fmt::Display for ObjectId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// What kind of object something is. For an object with a shape, this is
/// its *base*: what its shape starts from, before the edits recorded in
/// its [`Stack`]. More kinds (imported meshes, and much later joints) join
/// this list; nothing assumes it is complete.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ObjectKind {
    /// An empty object that holds others: a way to organise the scene and
    /// move things together. Has no shape of its own.
    Group,
    /// A ready-made shape built from settings: a cube, cylinder and so on.
    /// The settings stay editable, even after edits are recorded on top.
    Primitive(Primitive),
    /// A plain mesh, with no settings: what "Make editable" turns a shape
    /// into. Shared, as meshes can be large and are never changed in place.
    Mesh(Arc<Mesh>),
    /// An instance: shows another object's final shape, wherever it is put
    /// (decision 0055). Changing the original changes every instance. It
    /// has no edits of its own; making it editable gives it its own copy.
    Instance(ObjectId),
    /// A curve (decision 0138): ready-made or drawn points, drawn as a
    /// line, and the solid it makes (a sweep or a lathe), if any. It has
    /// no recorded edits: its points are edited directly, through
    /// commands; Bake into shape turns its solid into a plain mesh.
    Curve(crate::CurveObject),
    /// A lattice cage (decision 0144): a box of points that bends the
    /// shapes whose Lattice modifier names it. Drawn as lines; its points
    /// are edited directly in the Points mode, through commands. It has
    /// no shape of its own: it is never exported, and takes no edits,
    /// booleans or modifiers.
    Lattice(mesh::lattice::Lattice),
}

impl ObjectKind {
    /// The kind's name, used for new objects ("Group", "Cube").
    pub fn name(&self) -> &'static str {
        match self {
            Self::Group => tr("Group"),
            Self::Primitive(p) => p.name(),
            Self::Mesh(_) => tr("Mesh"),
            Self::Instance(_) => tr("Instance"),
            Self::Curve(c) => c.shape.name(),
            Self::Lattice(_) => tr("Lattice"),
        }
    }

    /// Whether this kind has a shape (and so can have edits recorded).
    pub fn has_shape(&self) -> bool {
        !matches!(self, Self::Group | Self::Lattice(_))
    }

    /// The base's box, in the object's own space, before any recorded
    /// edits, or `None` for a kind with no shape. For the final shape's
    /// box, ask the scene ([`crate::Scene::local_bounds`]).
    pub fn local_bounds(&self) -> Option<Bounds> {
        match self {
            Self::Group | Self::Instance(_) => None,
            Self::Lattice(l) => Bounds::around(l.points().iter().copied()),
            Self::Primitive(p) => Some(p.bounds()),
            Self::Mesh(mesh) => mesh.bounds(),
            Self::Curve(c) => {
                let line = c.shape.curve().bounds();
                let solid = c.mesh(None).and_then(|m| m.bounds());
                match (line, solid) {
                    (Some(a), Some(b)) => Some(a.union(b)),
                    (a, b) => a.or(b),
                }
            }
        }
    }

    /// The base's shape, in the object's own space, before any recorded
    /// edits, or `None` for a kind with no shape. For the final shape, ask
    /// the scene ([`crate::Scene::evaluated`]).
    pub fn mesh(&self) -> Option<Mesh> {
        match self {
            Self::Group | Self::Instance(_) | Self::Lattice(_) => None,
            Self::Primitive(p) => Some(p.mesh()),
            Self::Mesh(mesh) => Some((**mesh).clone()),
            // Without the scene, a sweep along another curve's cross-section
            // can't be made: ask the scene for the final shape.
            Self::Curve(c) => c.mesh(None),
        }
    }

    /// The cage, for a lattice object (decision 0144).
    pub fn lattice(&self) -> Option<&mesh::lattice::Lattice> {
        match self {
            Self::Lattice(l) => Some(l),
            _ => None,
        }
    }

    /// The curve, for a curve object (decision 0138).
    pub fn curve(&self) -> Option<&crate::CurveObject> {
        match self {
            Self::Curve(c) => Some(c),
            _ => None,
        }
    }
}

/// Where an object sits relative to its parent (or the world, for an
/// object at the top of the tree): position in centimetres, rotation as
/// heading, pitch and bank in radians, and scale. Only this local transform
/// is stored; where an object is in the world is always worked out from
/// its parents.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    /// Position, in centimetres.
    pub position: Vec3,
    /// Heading (around Z), pitch (around X) and bank (around Y), radians.
    pub rotation: Vec3,
    /// Size factor along each axis.
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    /// The transform as a matrix: scale, then bank, pitch and heading, then
    /// move into place.
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_translation(self.position)
            * Mat4::from_rotation_z(self.rotation.x)
            * Mat4::from_rotation_x(self.rotation.y)
            * Mat4::from_rotation_y(self.rotation.z)
            * Mat4::from_scale(self.scale)
    }

    /// The transform a matrix describes: the reverse of
    /// [`Self::matrix`]. A matrix that skews (scales along directions
    /// that aren't the object's own axes) can't be described exactly; the
    /// nearest transform without skew is given. `None` for a matrix that
    /// isn't usable (flattened to nothing, or not numbers).
    pub fn from_matrix(matrix: Mat4) -> Option<Self> {
        if !matrix.is_finite() || matrix.determinant().abs() < 1e-12 {
            return None;
        }
        let (scale, turn, position) = matrix.to_scale_rotation_translation();
        let (heading, pitch, bank) = turn.to_euler(glam::EulerRot::ZXY);
        let transform = Self {
            position,
            rotation: Vec3::new(heading, pitch, bank),
            scale,
        };
        transform.is_finite().then_some(transform)
    }

    /// The transform that places something at `matrix` seen from inside
    /// `around` (its group's place in the world): exactly, or when a
    /// stretched group makes that impossible, as near as a move, a turn and
    /// a scale can. The point it turns around stays exactly where it was.
    /// `None` when there is no way: `around` or `matrix` is flattened to
    /// nothing, or isn't made of numbers.
    pub fn placed_in(around: Mat4, matrix: Mat4) -> Option<Self> {
        // In twice the precision: going out and in again many times must
        // not wear the numbers down.
        let around = around.as_dmat4();
        let wanted = matrix.as_dmat4();
        if !around.is_finite() || !wanted.is_finite() || around.determinant().abs() < 1e-12 {
            return None;
        }
        let local = around.inverse() * wanted;
        let axes = [local.x_axis, local.y_axis, local.z_axis].map(DVec4::truncate);
        if axes.iter().any(|a| a.length_squared() < 1e-18) || local.determinant().abs() < 1e-18 {
            return None;
        }
        // A mirrored place is a turn with one axis the other way.
        let mirrored = local.determinant() < 0.0;
        let flip = if mirrored { -1.0 } else { 1.0 };
        let wanted = DMat3::from_cols(axes[0] * flip, axes[1], axes[2]);
        let mut scale = [wanted.x_axis, wanted.y_axis, wanted.z_axis].map(DVec3::length);
        let mut turn = nearest_turn(DMat3::from_cols(
            wanted.x_axis / scale[0],
            wanted.y_axis / scale[1],
            wanted.z_axis / scale[2],
        ))?;
        // Without a lean that is it. With one, the best turn depends on the
        // scale and the other way round: a few rounds settle both.
        for _ in 0..24 {
            let along = [
                turn.x_axis.dot(wanted.x_axis),
                turn.y_axis.dot(wanted.y_axis),
                turn.z_axis.dot(wanted.z_axis),
            ];
            let settled = along
                .iter()
                .zip(scale)
                .all(|(a, s)| (a - s).abs() <= s.abs() * 1e-9);
            scale = along;
            if settled {
                break;
            }
            turn = nearest_turn(DMat3::from_cols(
                wanted.x_axis * scale[0],
                wanted.y_axis * scale[1],
                wanted.z_axis * scale[2],
            ))?;
        }
        let (heading, pitch, bank) = glam::DQuat::from_mat3(&turn).to_euler(glam::EulerRot::ZXY);
        // A turn or a scale that is none, but for the last digits, is none.
        let tidy = |v: f64, none: f64| if (v - none).abs() < 1e-7 { none } else { v } as f32;
        let transform = Self {
            position: local.w_axis.truncate().as_vec3(),
            rotation: Vec3::new(tidy(heading, 0.0), tidy(pitch, 0.0), tidy(bank, 0.0)),
            scale: Vec3::new(
                tidy(scale[0], 1.0) * flip as f32,
                tidy(scale[1], 1.0),
                tidy(scale[2], 1.0),
            ),
        };
        transform.is_finite().then_some(transform)
    }

    /// Whether every value is a number.
    pub fn is_finite(&self) -> bool {
        self.position.is_finite() && self.rotation.is_finite() && self.scale.is_finite()
    }
}

/// The turn nearest to `matrix` (its polar part), by averaging it with its
/// inverse turned over until it stands still. `None` for a flattened one.
fn nearest_turn(matrix: DMat3) -> Option<DMat3> {
    let mut turn = matrix;
    for _ in 0..40 {
        let determinant = turn.determinant();
        if !determinant.is_finite() || determinant.abs() < 1e-18 {
            return None;
        }
        // Brought to the size of a turn first, so that it settles fast.
        let size = determinant.abs().cbrt();
        let scaled = turn * (1.0 / size);
        let next = (scaled + scaled.inverse().transpose()) * 0.5;
        let still = next.abs_diff_eq(turn, 1e-13);
        turn = next;
        if still {
            break;
        }
    }
    turn.is_finite().then_some(turn)
}

/// Which parts of an object's placement to apply (decision 0089).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ApplyParts {
    /// Its position: the pivot goes to its parent's centre (the world's,
    /// at the top).
    pub position: bool,
    /// Its rotation: back to 0°.
    pub rotation: bool,
    /// Its scale: back to 100%.
    pub scale: bool,
}

impl ApplyParts {
    /// Rotation and scale: the usual choice, keeping the object where it
    /// is.
    pub const ROTATION_AND_SCALE: Self = Self {
        position: false,
        rotation: true,
        scale: true,
    };
    /// Position, rotation and scale.
    pub const ALL: Self = Self {
        position: true,
        rotation: true,
        scale: true,
    };

    /// `transform` with these parts gone back to none.
    pub fn kept(self, transform: Transform) -> Transform {
        let standard = Transform::default();
        Transform {
            position: if self.position {
                standard.position
            } else {
                transform.position
            },
            rotation: if self.rotation {
                standard.rotation
            } else {
                transform.rotation
            },
            scale: if self.scale {
                standard.scale
            } else {
                transform.scale
            },
        }
    }

    /// What is applied, in words: "scale", "rotation and scale",
    /// "position, rotation and scale".
    pub fn name(self) -> String {
        let names: Vec<&str> = [
            (self.position, tr("position")),
            (self.rotation, tr("rotation")),
            (self.scale, tr("scale")),
        ]
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| name)
        .collect();
        match names.as_slice() {
            [] => tr("nothing").to_string(),
            [one] => (*one).to_string(),
            [first, last] => trf!("{} and {}", first, last),
            [a, b, c] => trf!("{}, {} and {}", a, b, c),
            _ => unreachable!("three parts at most"),
        }
    }
}

/// One object in the scene.
#[derive(Debug, Clone, PartialEq)]
pub struct Object {
    /// The name shown in the Objects panel. Never empty.
    pub name: String,
    /// What it is.
    pub kind: ObjectKind,
    /// Whether it is shown in the viewport. An object is only seen if its
    /// parents are shown too.
    pub visible: bool,
    /// Where it is, relative to its parent: where its pivot (its axis) is,
    /// which way the pivot turns and how it scales. Children sit relative
    /// to it.
    pub transform: Transform,
    /// Where its shape sits relative to its pivot (decision 0068): moving
    /// the pivot on its own changes this the opposite way, so the shape
    /// stays put. Usually nothing (the shape sits on its pivot, as made).
    pub offset: Transform,
    /// The edits recorded on top of its base, in layers. Always empty for
    /// a group. Changed only through commands.
    pub stack: Stack,
    /// Its materials (decision 0074): its polygons' slot numbers point
    /// into this list. Empty until one is added: every polygon then uses
    /// the standard material ([`Material::standard`]).
    pub materials: Vec<Material>,
    /// The collision shape a game engine makes for it (decision 0078).
    pub collision: Collision,
    /// How *Wrapped in parts* splits it (decision 0151): kept when another
    /// collision is chosen, so choosing it again brings them back.
    pub collision_parts: mesh::convex_parts::ConvexPartsOptions,
    /// Its levels of detail (decision 0155): simpler copies of its shape
    /// for a game to draw far away. Off for most objects; its settings are
    /// kept while off.
    pub lods: crate::lod::Lods,
    /// Its live mirror, if it has one (decision 0088): mirrored copies of
    /// its shape, drawn and exported as part of it.
    pub mirror: Option<LiveMirror>,
    /// Where its shading breaks (decision 0126): by angle (the standard,
    /// [`STANDARD_SMOOTHING_ANGLE`]), or only where edges are marked hard.
    /// Marking edges on an object smoothed by angle switches it to its
    /// marks, keeping the angle's edges as marks first.
    pub hardness: mesh::Hardness,
    /// Its booleans (decision 0135): other objects that cut it, in
    /// order. Empty for most objects.
    pub booleans: Vec<crate::Boolean>,
    /// Its modifiers (decision 0142), first to last: worked out after its
    /// edits, booleans and live mirror. Empty for most objects.
    pub modifiers: Vec<crate::Modifier>,
    /// Its outline for cartoon looks (decision 0201), if it has one.
    pub outline: Option<Outline>,
}

/// A cartoon outline round an object (decision 0201): drawn in the
/// viewport, and exported as an inside-out shell (and a Godot shader).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// How thick it is, in centimetres.
    pub width: f32,
    /// Its colour (sRGB).
    pub colour: [u8; 3],
}

impl Outline {
    /// The thinnest and thickest outlines, in centimetres.
    pub const WIDTHS: std::ops::RangeInclusive<f32> = 0.05..=50.0;

    /// Whether its width is a real number in range.
    pub fn is_valid(&self) -> bool {
        self.width.is_finite() && Self::WIDTHS.contains(&self.width)
    }
}

impl Default for Outline {
    /// One centimetre of near-black, a little warm: reads as ink.
    fn default() -> Self {
        Self {
            width: 1.0,
            colour: [28, 22, 26],
        }
    }
}

/// The angle new objects are smoothed by: edges where polygons meet more
/// sharply than this are hard (decision 0126, from decision 0064's
/// automatic hard edges).
pub const STANDARD_SMOOTHING_ANGLE: f32 = 30.0;

/// Whether `hardness` makes sense: an angle that is a real number within
/// 0–180°.
pub fn hardness_is_valid(hardness: mesh::Hardness) -> bool {
    match hardness {
        mesh::Hardness::Marked => true,
        mesh::Hardness::ByAngle(a) => a.is_finite() && (0.0..=180.0).contains(&a),
    }
}

/// A live mirror ([decision 0088](../../../docs/decisions/0088-live-mirror.md)):
/// the object's shape is shown and exported with mirrored copies of itself
/// across planes of the world, welded where they meet. Its edits stay on
/// the shape itself; the copies follow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveMirror {
    /// Which axes it mirrors across: X (left and right), Y (front and
    /// back), Z (top and bottom). At least one. The object's own axes when
    /// `on_object`, otherwise the world's.
    pub axes: [bool; 3],
    /// The point the mirror planes go through: in the object's own space
    /// (from its pivot) when `on_object`, otherwise in the world.
    pub centre: glam::Vec3,
    /// Points this close to the seam and to each other become one, in
    /// centimetres; 0 welds nothing.
    pub weld_distance: f32,
    /// Whether the mirror belongs to the object (decision 0126): its
    /// planes go through the object's pivot (and `centre` from it) along
    /// its own axes, so they move and turn with it. Mirrors made before
    /// stay in the world.
    pub on_object: bool,
}

impl LiveMirror {
    /// The standard weld distance: 0.1 cm.
    pub const WELD_DISTANCE: f32 = 0.1;
    /// The largest weld distance: 10 cm.
    pub const MAX_WELD_DISTANCE: f32 = 10.0;
    /// The furthest the mirror may be moved from the world centre: 1 km.
    pub const MAX_CENTRE: f32 = 100_000.0;

    /// Across X, through the world centre, with the standard weld.
    pub fn across_x() -> Self {
        Self {
            axes: [true, false, false],
            centre: glam::Vec3::ZERO,
            weld_distance: Self::WELD_DISTANCE,
            on_object: false,
        }
    }

    /// Across the object's own X, through its pivot, with the standard
    /// weld: what the Symmetry button gives (decision 0126).
    pub fn on_object_x() -> Self {
        Self {
            on_object: true,
            ..Self::across_x()
        }
    }

    /// Whether it makes sense: an axis on, real numbers in range.
    pub fn is_valid(&self) -> bool {
        self.axes.contains(&true)
            && self.centre.is_finite()
            && self.centre.abs().max_element() <= Self::MAX_CENTRE
            && (0.0..=Self::MAX_WELD_DISTANCE).contains(&self.weld_distance)
    }
}

/// The collision shape a game engine makes for an object
/// ([decision 0078](../../../docs/decisions/0078-kit-export.md)): Godot
/// reads it from the exported names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Collision {
    /// None (the standard).
    #[default]
    None,
    /// The shape itself, exactly: accurate, for walls and floors that
    /// don't move.
    Mesh,
    /// The shape wrapped tightly with no dents (its convex hull): cheap,
    /// and it can move.
    Convex,
    /// The shape split into a few convex parts, each wrapped (decision
    /// 0151), following its dents: nearly as cheap as one, and things fit
    /// under arches and into hollows.
    Parts,
    /// A box around the shape: the cheapest.
    Box,
}

impl Collision {
    /// Every kind, in the order the Attributes panel lists them.
    pub const ALL: [Self; 5] = [Self::None, Self::Mesh, Self::Convex, Self::Parts, Self::Box];

    /// Its name.
    pub fn name(self) -> &'static str {
        match self {
            Self::None => tr("None"),
            Self::Mesh => tr("The shape itself"),
            Self::Convex => tr("Wrapped (convex)"),
            Self::Parts => tr("Wrapped in parts (convex)"),
            Self::Box => tr("A box"),
        }
    }

    /// What it is for, in a sentence.
    pub fn description(self) -> &'static str {
        match self {
            Self::None => tr("No collision: things pass through it"),
            Self::Mesh => tr(
                "Collides exactly with the shape: accurate, for walls, floors and other parts \
                 that don't move",
            ),
            Self::Convex => tr(
                "Collides with the shape wrapped tightly, dents filled in: cheaper, and it can \
                 move",
            ),
            Self::Parts => tr(
                "Collides with a few wrapped parts that follow the shape's dents: nearly as cheap \
                 as Wrapped, and things fit under arches and into hollows",
            ),
            Self::Box => tr("Collides with a box around the shape: the cheapest"),
        }
    }
}

/// A material: a name game engines and Substance Painter know it by, and
/// a colour to show it with (real materials arrive with texturing).
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Its name. Materials of the same name are one material in an
    /// export, across objects.
    pub name: String,
    /// Its colour (red, green, blue, 0 to 1).
    pub color: [f32; 3],
}

impl Material {
    /// The material every polygon uses until the object has others: the
    /// viewport's grey, called "Default" (in the language in use).
    pub fn standard() -> Self {
        Self {
            name: tr("Default").to_string(),
            color: [0.735, 0.735, 0.74],
        }
    }

    /// Whether its colour is real numbers from 0 to 1 and its name isn't
    /// empty.
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty() && self.color.iter().all(|c| (0.0..=1.0).contains(c))
    }
}

impl Object {
    /// A new, visible object of `kind`, named after it, in place.
    pub fn new(kind: ObjectKind) -> Self {
        Self {
            name: kind.name().to_string(),
            kind,
            visible: true,
            transform: Transform::default(),
            offset: Transform::default(),
            stack: Stack::default(),
            materials: Vec::new(),
            collision: Collision::None,
            collision_parts: mesh::convex_parts::ConvexPartsOptions::default(),
            lods: crate::lod::Lods::default(),
            mirror: None,
            hardness: mesh::Hardness::ByAngle(STANDARD_SMOOTHING_ANGLE),
            booleans: Vec::new(),
            modifiers: Vec::new(),
            outline: None,
        }
    }

    /// Its materials as its polygons see them: its own list, or just the
    /// standard material while it has none.
    pub fn material_list(&self) -> Vec<Material> {
        if self.materials.is_empty() {
            vec![Material::standard()]
        } else {
            self.materials.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_objects_are_named_after_their_kind_and_shown() {
        let group = Object::new(ObjectKind::Group);
        assert_eq!(group.name, "Group");
        assert!(group.visible);
        assert_eq!(group.transform, Transform::default());
        assert_eq!(group.kind.local_bounds(), None);
        assert_eq!(group.kind.mesh(), None);
        let cube = Object::new(ObjectKind::Primitive(Primitive::Cube(Default::default())));
        assert_eq!(cube.name, "Cube");
        let bounds = cube.kind.local_bounds().unwrap();
        assert_eq!(bounds.size(), glam::Vec3::splat(100.0));
        assert_eq!(cube.kind.mesh().unwrap().face_count(), 6);
        assert!(cube.stack.is_empty());
        assert!(cube.kind.has_shape());
        assert!(!group.kind.has_shape());
    }

    #[test]
    fn a_mesh_base_is_its_own_shape() {
        let mesh = Arc::new(Primitive::Cube(Default::default()).mesh());
        let kind = ObjectKind::Mesh(Arc::clone(&mesh));
        assert_eq!(kind.name(), "Mesh");
        assert!(kind.has_shape());
        assert_eq!(kind.local_bounds(), mesh.bounds());
        assert_eq!(kind.mesh().as_ref(), Some(&*mesh));
        let empty = ObjectKind::Mesh(Arc::new(Mesh::new()));
        assert_eq!(empty.local_bounds(), None, "an empty mesh has no box");
    }

    #[test]
    fn the_default_transform_changes_nothing() {
        assert_eq!(Transform::default().matrix(), Mat4::IDENTITY);
    }

    #[test]
    fn transforms_scale_turn_then_move() {
        let t = Transform {
            position: Vec3::new(10.0, 0.0, 0.0),
            rotation: Vec3::new(std::f32::consts::FRAC_PI_2, 0.0, 0.0),
            scale: Vec3::splat(2.0),
        };
        // X scaled to 2, turned a quarter around Z onto Y, moved along X.
        let p = t.matrix().transform_point3(Vec3::X);
        assert!((p - Vec3::new(10.0, 2.0, 0.0)).length() < 1e-5, "{p}");
    }

    #[test]
    fn ids_show_as_numbers() {
        assert_eq!(ObjectId(7).to_string(), "#7");
        assert_eq!(ObjectId(7).get(), 7);
    }
}
