//! The object tree, and the small reversible edits every change to it is
//! made of.

use crate::object::{Object, ObjectId, ObjectKind, Transform};
use crate::stack::{Entry, EvalContext, Evaluated, Layer, SharedCache};
use crate::units::Units;
use glam::{Mat4, Vec3};
use mesh::Bounds;
use std::collections::{BTreeMap, BTreeSet};
use words::{text, tr, trf};

/// The longest name an object or an edit layer may be given, in
/// characters. Longer ones, which only a script or a slip of the hand
/// makes, would fill the undo history and the panels.
pub const MAX_NAME: usize = 256;

/// Something that went wrong changing the scene, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneError {
    /// No object has this id (it may have been deleted).
    UnknownObject(ObjectId),
    /// An object can't go inside itself or inside one of its own children.
    NestedInItself,
    /// Names can't be empty.
    EmptyName,
    /// A name longer than [`MAX_NAME`] characters was given.
    LongName,
    /// Nothing to undo or redo, or the history no longer matches the scene.
    History(&'static str),
    /// Settings for one kind of primitive were given to something else.
    WrongKind(&'static str),
    /// Edits can only be recorded on an object with a shape, not a group.
    NoShape,
    /// An instance shows its original's shape and has no edits of its own.
    Instance,
    /// A position, turn or size that isn't a number.
    NotANumber,
    /// More materials than an object can have.
    TooManyMaterials,
    /// Booleans that can't be set up (decision 0135).
    Boolean(crate::BooleanRefusal),
    /// Modifiers that can't be set up (decision 0142).
    Modifier(crate::ModifierRefusal),
    /// A curve change that can't be made (decision 0138), with the reason,
    /// marked with `text!` where it is made.
    Curve(&'static str),
    /// A lattice cage change that can't be made (decision 0144), with the
    /// reason, marked with `text!` where it is made.
    Lattice(&'static str),
    /// A level of detail change that can't be made (decision 0165), with
    /// the reason, marked with `text!` where it is made.
    Level(&'static str),
    /// A texture set change that can't be made (decision 0177), with the
    /// reason, marked with `text!` where it is made.
    Paint(&'static str),
    /// A material graph change that can't be made (decision 0257), with
    /// the reason in plain words and ways to make it work.
    Graph(matgraph::Refusal),
    /// An object's placement that can't be applied without changing how the
    /// object looks (decision 0325).
    Apply {
        /// The modifier in the way, by name, if it is one.
        modifier: Option<&'static str>,
        /// Why, marked with `text!` where it is made, with a place for the
        /// modifier's name if it has one.
        why: &'static str,
    },
    /// A script is working on the project (decision 0302): changes wait
    /// until it ends.
    Held,
    /// Something is being worked out from what would change, away from the
    /// interface (decision 0330): what, in words.
    Busy(String),
}

impl std::fmt::Display for SceneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownObject(id) => f.write_str(&trf!("there is no object {}", id)),
            Self::NestedInItself => f.write_str(tr(
                "an object can't go inside itself or one of its children",
            )),
            Self::EmptyName => f.write_str(tr("a name can't be empty")),
            Self::LongName => {
                f.write_str(&trf!("a name can be at most {} characters long", MAX_NAME))
            }
            // Its reasons are marked with `text!` where they're made.
            Self::History(why) => f.write_str(tr(why)),
            Self::WrongKind(kind) => f.write_str(&trf!(
                "{} settings can only be given to a {}",
                kind,
                kind.to_lowercase()
            )),
            Self::NoShape => f.write_str(tr("a group has no shape to edit")),
            Self::Instance => f.write_str(tr(
                "it's an instance: edit its original, or make it editable to give it its own shape",
            )),
            Self::NotANumber => f.write_str(tr("a value isn't a number")),
            Self::TooManyMaterials => f.write_str(&trf!(
                "an object can have at most {} materials",
                mesh::material::MAX_SLOTS
            )),
            Self::Boolean(why) => write!(f, "{why}"),
            Self::Modifier(why) => write!(f, "{why}"),
            Self::Graph(why) => write!(f, "{why}"),
            Self::Apply {
                modifier: Some(name),
                why,
            } => f.write_str(&words::fill(tr(why), &[name as &dyn std::fmt::Display])),
            Self::Apply { why, .. } => f.write_str(tr(why)),
            Self::Held => f.write_str(tr(
                "a script is running on this project: wait for it to finish, or stop it with Esc",
            )),
            Self::Busy(why) => f.write_str(why),
            Self::Curve(why) | Self::Lattice(why) | Self::Level(why) | Self::Paint(why) => {
                f.write_str(tr(why))
            }
        }
    }
}

impl std::error::Error for SceneError {}

/// Where an object sits in the tree: under which parent (`None` for the top
/// of the tree) and at which position among its brothers and sisters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The parent, or `None` for the top level.
    pub parent: Option<ObjectId>,
    /// Position among the parent's children, from 0.
    pub index: usize,
}

/// One small, reversible change to the tree. Every command is made of
/// these, recorded as they are applied, so undo can apply their opposites
/// in reverse order and land exactly where it started.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    /// Puts a new object (with no children) at `place`.
    Insert {
        id: ObjectId,
        object: Object,
        place: Place,
    },
    /// Takes out an object that has no children, from `place`.
    Remove {
        id: ObjectId,
        object: Object,
        place: Place,
    },
    /// Moves an object (with its children) from one place to another.
    /// `to.index` counts positions with the object already taken out.
    Relocate {
        id: ObjectId,
        from: Place,
        to: Place,
    },
    /// Changes a name.
    Rename {
        id: ObjectId,
        before: String,
        after: String,
    },
    /// Shows or hides an object.
    SetVisible {
        id: ObjectId,
        before: bool,
        after: bool,
    },
    /// Moves, turns or scales an object (its transform, relative to its
    /// parent).
    SetTransform {
        id: ObjectId,
        before: Transform,
        after: Transform,
    },
    /// Changes the project's units.
    SetUnits { before: Units, after: Units },
    /// Changes the project's kit grid (decision 0160).
    SetKitGrid {
        before: crate::KitGrid,
        after: crate::KitGrid,
    },
    /// Changes the project's game project folder.
    SetExportTarget {
        before: Option<crate::ExportTarget>,
        after: Option<crate::ExportTarget>,
    },
    /// Changes the project's texture settings.
    SetTexture {
        before: crate::TextureSettings,
        after: crate::TextureSettings,
    },
    /// Changes how the project's edits mend UVs.
    SetMending {
        before: crate::MendOptions,
        after: crate::MendOptions,
    },
    /// Changes the project's trim sheet.
    SetTrim {
        before: crate::TrimSheet,
        after: crate::TrimSheet,
    },
    /// Gives a material's texture set new layers or settings, or adds or
    /// removes it (decision 0177). The images' tiles are shared, so only
    /// those that changed cost memory.
    SetTextureSet {
        material: String,
        before: Option<std::sync::Arc<paint::TextureSet>>,
        after: Option<std::sync::Arc<paint::TextureSet>>,
    },
    /// Changes the project's colour palettes (decision 0183).
    SetPalettes {
        before: Vec<paint::palette::Palette>,
        after: Vec<paint::palette::Palette>,
    },
    /// Changes the project's reference picture (decision 0355), shared.
    SetReference {
        before: Option<paint::Reference>,
        after: Option<paint::Reference>,
    },
    /// Adds, changes or removes one of the project's material graphs
    /// (decision 0257). Graphs are shared, so only one that changed costs
    /// memory.
    SetGraph {
        id: matgraph::GraphId,
        before: Option<std::sync::Arc<matgraph::Graph>>,
        after: Option<std::sync::Arc<matgraph::Graph>>,
    },
    /// Adds, changes or removes one of the project's own boxes (decision
    /// 0263): shared, as graphs are.
    SetOwnBox {
        id: String,
        before: Option<std::sync::Arc<matgraph::OwnBox>>,
        after: Option<std::sync::Arc<matgraph::OwnBox>>,
    },
    /// Changes the project's unwrap recipes.
    SetRecipes {
        before: Vec<crate::UnwrapRecipe>,
        after: Vec<crate::UnwrapRecipe>,
    },
    /// Changes the scripts kept with the project.
    SetScripts {
        before: std::sync::Arc<[crate::ProjectScript]>,
        after: std::sync::Arc<[crate::ProjectScript]>,
    },
    /// Changes the project's Unwrap History.
    SetVersions {
        before: Vec<crate::UvVersion>,
        after: Vec<crate::UvVersion>,
    },
    /// Changes an object's live mirror.
    SetMirror {
        id: ObjectId,
        before: Option<crate::LiveMirror>,
        after: Option<crate::LiveMirror>,
    },
    /// Changes an object's booleans (decision 0135).
    SetBooleans {
        id: ObjectId,
        before: Vec<crate::Boolean>,
        after: Vec<crate::Boolean>,
    },
    /// Changes an object's modifiers (decision 0142).
    SetModifiers {
        id: ObjectId,
        before: Vec<crate::Modifier>,
        after: Vec<crate::Modifier>,
    },
    /// Changes where an object's shading breaks (decision 0126).
    SetHardness {
        id: ObjectId,
        before: mesh::Hardness,
        after: mesh::Hardness,
    },
    /// Changes an object's collision shape.
    SetCollision {
        id: ObjectId,
        before: crate::Collision,
        after: crate::Collision,
    },
    /// Changes how an object is split for collision in parts (decision
    /// 0151).
    SetCollisionParts {
        id: ObjectId,
        before: mesh::convex_parts::ConvexPartsOptions,
        after: mesh::convex_parts::ConvexPartsOptions,
    },
    /// Changes an object's outline (decision 0201).
    SetOutline {
        id: ObjectId,
        before: Option<crate::Outline>,
        after: Option<crate::Outline>,
    },
    /// Changes an object's levels of detail (decision 0155).
    SetLods {
        id: ObjectId,
        before: Box<crate::lod::Lods>,
        after: Box<crate::lod::Lods>,
    },
    /// Changes an object's list of materials.
    SetMaterials {
        id: ObjectId,
        before: Vec<crate::Material>,
        after: Vec<crate::Material>,
    },
    /// Moves an object's shape relative to its pivot (its offset).
    SetOffset {
        id: ObjectId,
        before: Transform,
        after: Transform,
    },
    /// Changes what an object is: a primitive's settings, for example.
    SetKind {
        id: ObjectId,
        before: ObjectKind,
        after: ObjectKind,
    },
    /// Adds a layer to an object's stack, at `index` (from the bottom).
    InsertLayer {
        id: ObjectId,
        index: usize,
        layer: Layer,
    },
    /// Takes a layer, with its operations, out of an object's stack.
    RemoveLayer {
        id: ObjectId,
        index: usize,
        layer: Layer,
    },
    /// Adds a recorded edit to one of an object's layers, at `index`.
    InsertEntry {
        id: ObjectId,
        layer: usize,
        index: usize,
        entry: Entry,
    },
    /// Takes a recorded edit out of one of an object's layers.
    RemoveEntry {
        id: ObjectId,
        layer: usize,
        index: usize,
        entry: Entry,
    },
}

impl Edit {
    /// Whether the edit leaves everything as it was.
    pub(crate) fn changes_nothing(&self) -> bool {
        match self {
            Self::Insert { .. }
            | Self::Remove { .. }
            | Self::InsertLayer { .. }
            | Self::RemoveLayer { .. }
            | Self::InsertEntry { .. }
            | Self::RemoveEntry { .. } => false,
            Self::Relocate { from, to, .. } => from == to,
            Self::Rename { before, after, .. } => before == after,
            Self::SetVisible { before, after, .. } => before == after,
            Self::SetKind { before, after, .. } => before == after,
            Self::SetUnits { before, after } => before == after,
            Self::SetKitGrid { before, after } => before == after,
            Self::SetExportTarget { before, after } => before == after,
            Self::SetTexture { before, after } => before == after,
            Self::SetMending { before, after } => before == after,
            Self::SetTrim { before, after } => before == after,
            Self::SetTextureSet { before, after, .. } => before == after,
            Self::SetPalettes { before, after } => before == after,
            Self::SetReference { before, after } => before == after,
            Self::SetVersions { before, after } => before == after,
            Self::SetRecipes { before, after } => before == after,
            Self::SetScripts { before, after } => before == after,
            Self::SetGraph { before, after, .. } => before == after,
            Self::SetOwnBox { before, after, .. } => before == after,
            Self::SetMaterials { before, after, .. } => before == after,
            Self::SetCollision { before, after, .. } => before == after,
            Self::SetCollisionParts { before, after, .. } => before == after,
            Self::SetLods { before, after, .. } => before == after,
            Self::SetOutline { before, after, .. } => before == after,
            Self::SetHardness { before, after, .. } => before == after,
            Self::SetMirror { before, after, .. } => before == after,
            Self::SetBooleans { before, after, .. } => before == after,
            Self::SetModifiers { before, after, .. } => before == after,
            Self::SetTransform { before, after, .. } | Self::SetOffset { before, after, .. } => {
                before == after
            }
        }
    }

    /// The edit that undoes this one.
    pub(crate) fn inverse(&self) -> Self {
        match self.clone() {
            Self::Insert { id, object, place } => Self::Remove { id, object, place },
            Self::Remove { id, object, place } => Self::Insert { id, object, place },
            Self::Relocate { id, from, to } => Self::Relocate {
                id,
                from: to,
                to: from,
            },
            Self::Rename { id, before, after } => Self::Rename {
                id,
                before: after,
                after: before,
            },
            Self::SetVisible { id, before, after } => Self::SetVisible {
                id,
                before: after,
                after: before,
            },
            Self::SetKind { id, before, after } => Self::SetKind {
                id,
                before: after,
                after: before,
            },
            Self::SetUnits { before, after } => Self::SetUnits {
                before: after,
                after: before,
            },
            Self::SetKitGrid { before, after } => Self::SetKitGrid {
                before: after,
                after: before,
            },
            Self::SetExportTarget { before, after } => Self::SetExportTarget {
                before: after,
                after: before,
            },
            Self::SetTexture { before, after } => Self::SetTexture {
                before: after,
                after: before,
            },
            Self::SetTextureSet {
                material,
                before,
                after,
            } => Self::SetTextureSet {
                material: material.clone(),
                before: after.clone(),
                after: before.clone(),
            },
            Self::SetTrim { before, after } => Self::SetTrim {
                before: after,
                after: before,
            },
            Self::SetReference { before, after } => Self::SetReference {
                before: after.clone(),
                after: before.clone(),
            },
            Self::SetPalettes { before, after } => Self::SetPalettes {
                before: after.clone(),
                after: before.clone(),
            },
            Self::SetVersions { before, after } => Self::SetVersions {
                before: after,
                after: before,
            },
            Self::SetRecipes { before, after } => Self::SetRecipes {
                before: after,
                after: before,
            },
            Self::SetScripts { before, after } => Self::SetScripts {
                before: after,
                after: before,
            },
            Self::SetGraph { id, before, after } => Self::SetGraph {
                id,
                before: after,
                after: before,
            },
            Self::SetOwnBox { id, before, after } => Self::SetOwnBox {
                id,
                before: after,
                after: before,
            },
            Self::SetMending { before, after } => Self::SetMending {
                before: after,
                after: before,
            },
            Self::SetCollision { id, before, after } => Self::SetCollision {
                id,
                before: after,
                after: before,
            },
            Self::SetCollisionParts { id, before, after } => Self::SetCollisionParts {
                id,
                before: after,
                after: before,
            },
            Self::SetOutline { id, before, after } => Self::SetOutline {
                id,
                before: after,
                after: before,
            },
            Self::SetLods { id, before, after } => Self::SetLods {
                id,
                before: after,
                after: before,
            },
            Self::SetHardness { id, before, after } => Self::SetHardness {
                id,
                before: after,
                after: before,
            },
            Self::SetMirror { id, before, after } => Self::SetMirror {
                id,
                before: after,
                after: before,
            },
            Self::SetBooleans { id, before, after } => Self::SetBooleans {
                id,
                before: after,
                after: before,
            },
            Self::SetModifiers { id, before, after } => Self::SetModifiers {
                id,
                before: after,
                after: before,
            },
            Self::SetMaterials { id, before, after } => Self::SetMaterials {
                id,
                before: after,
                after: before,
            },
            Self::SetOffset { id, before, after } => Self::SetOffset {
                id,
                before: after,
                after: before,
            },
            Self::SetTransform { id, before, after } => Self::SetTransform {
                id,
                before: after,
                after: before,
            },
            Self::InsertLayer { id, index, layer } => Self::RemoveLayer { id, index, layer },
            Self::RemoveLayer { id, index, layer } => Self::InsertLayer { id, index, layer },
            Self::InsertEntry {
                id,
                layer,
                index,
                entry,
            } => Self::RemoveEntry {
                id,
                layer,
                index,
                entry,
            },
            Self::RemoveEntry {
                id,
                layer,
                index,
                entry,
            } => Self::InsertEntry {
                id,
                layer,
                index,
                entry,
            },
        }
    }
}

/// An object with its place in the tree.
#[derive(Debug, Clone, PartialEq)]
struct Node {
    object: Object,
    parent: Option<ObjectId>,
    children: Vec<ObjectId>,
}

/// Object ids at or above this are refused when a scene is rebuilt from
/// a file: far more than any scene could use, and safe from counting
/// past the largest number.
const MAX_OBJECT_ID: u64 = u64::MAX / 2;

/// The longest Bake window settings text a project keeps, in bytes
/// (decision 0254).
pub const MAX_BAKE_SETTINGS: usize = 4 * 1024;

/// Every object in the scene, arranged in a tree: objects can sit inside
/// other objects, and the order among brothers and sisters matters (it is
/// the order the Objects panel lists them in).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    nodes: BTreeMap<ObjectId, Node>,
    /// The objects at the top of the tree, in order.
    roots: Vec<ObjectId>,
    /// The next new object's id.
    next_id: u64,
    /// The project's units (decision 0068).
    units: Units,
    /// The project's kit grid (decision 0160).
    kit_grid: crate::KitGrid,
    /// The project's game project folder, if any (decision 0076).
    export_target: Option<crate::ExportTarget>,
    /// The project's texture settings (decision 0100).
    texture: crate::TextureSettings,
    /// The project's trim sheet (decision 0106).
    trim: crate::TrimSheet,
    /// The project's texture sets, by material name (decision 0177).
    paint: paint::PaintStore,
    /// How the project's edits mend UVs (decision 0110).
    mending: crate::MendOptions,
    /// The project's Unwrap History (decision 0346), oldest first.
    versions: Vec<crate::UvVersion>,
    /// The project's unwrap recipes (decision 0246).
    recipes: Vec<crate::UnwrapRecipe>,
    /// The scripts kept with the project (decision 0307), shared so a
    /// copy of the scene and an undo step cost nothing.
    scripts: std::sync::Arc<[crate::ProjectScript]>,
    /// The project's material graphs (decision 0257).
    graphs: matgraph::GraphStore,
    /// The Bake window's settings (decision 0254), as text the interface
    /// writes and reads; empty for the standard settings.
    bake_settings: String,
    /// Each object's evaluated shape, layer by layer (not part of what the
    /// scene is: copies start empty, and it never affects equality).
    pub(crate) cache: SharedCache,
    /// Each kept object's booleans' result (decision 0135), the same way.
    pub(crate) cuts: crate::boolean::CutCache,
    /// Each object's modifiers' results (decision 0142), the same way.
    pub(crate) stacks: crate::modifier::StackCache,
    /// Each object's collision shapes (decision 0151), the same way.
    pub(crate) collisions: crate::collision::CollisionCache,
    /// Each object's levels of detail (decision 0155), the same way.
    pub(crate) lods: crate::lod::LodCache,
}

impl Scene {
    /// An empty scene.
    pub fn new() -> Self {
        Self::default()
    }

    /// Rebuilds a saved scene. `objects` lists every object with its id
    /// and parent, parents before their children and children in order
    /// (as [`Self::walk`] lists them). `next_id` is the id the next new
    /// object gets; it is raised past every id listed, so ids are never
    /// reused. Everything is checked, as it may come from a damaged file:
    /// ids must be unique, parents listed earlier, names not empty, and
    /// groups without edits.
    pub fn from_objects(
        objects: impl IntoIterator<Item = (ObjectId, Option<ObjectId>, Object)>,
        next_id: u64,
    ) -> Result<Self, SceneError> {
        let mut scene = Self::new();
        for (id, parent, object) in objects {
            if object.name.trim().is_empty() {
                return Err(SceneError::EmptyName);
            }
            if !object.kind.has_shape() && !object.stack.is_empty() {
                return Err(SceneError::NoShape);
            }
            if matches!(object.kind, ObjectKind::Instance(_)) && !object.stack.is_empty() {
                return Err(SceneError::Instance);
            }
            if matches!(object.kind, ObjectKind::Curve(_)) && !object.stack.is_empty() {
                return Err(SceneError::Curve(crate::curve::RECORD_ON_CURVE));
            }
            if object.stack.repeated_edit_id().is_some() {
                return Err(SceneError::History(text!(
                    "two of an object's edits have the same id"
                )));
            }
            if scene.contains(id) {
                return Err(SceneError::History(text!("two objects have the same id")));
            }
            if id.0 >= MAX_OBJECT_ID {
                return Err(SceneError::History(text!(
                    "an object's id is impossibly large"
                )));
            }
            if let Some(p) = parent
                && !scene.contains(p)
            {
                return Err(SceneError::UnknownObject(p));
            }
            let index = scene.children(parent).len();
            scene.apply(&Edit::Insert {
                id,
                object,
                place: Place { parent, index },
            })?;
        }
        // An empty group may stand in for a curve or a cage that a later
        // part of the file gives back, so an instance may show one for
        // now; `check_opened` checks again once everything is in.
        scene.check_instances(|kind| kind.has_shape() || *kind == ObjectKind::Group)?;
        // Every curve's cross-section is another curve (decision 0138).
        scene.check_profiles()?;
        // Every boolean's cutters are shapes in the scene, with no loops
        // (decision 0135), and so are modifiers' sources (decision 0142).
        for (id, _) in scene.walk() {
            let booleans = scene.booleans(id).to_vec();
            scene
                .check_booleans(id, &booleans)
                .map_err(SceneError::Boolean)?;
            let modifiers = scene.modifiers(id).to_vec();
            scene
                .check_modifiers(id, &modifiers)
                .map_err(SceneError::Modifier)?;
        }
        scene.next_id = scene.next_id.max(next_id.min(MAX_OBJECT_ID));
        Ok(scene)
    }

    /// Checks every instance shows an object that is there, of a kind
    /// `is_shape` accepts, and not another instance.
    fn check_instances(&self, is_shape: impl Fn(&ObjectKind) -> bool) -> Result<(), SceneError> {
        for (id, _) in self.walk() {
            if let Some(ObjectKind::Instance(source)) = self.object(id).map(|o| &o.kind) {
                match self.object(*source).map(|o| &o.kind) {
                    None => return Err(SceneError::UnknownObject(*source)),
                    Some(ObjectKind::Instance(_)) => {
                        return Err(SceneError::History(text!(
                            "an instance shows another instance"
                        )));
                    }
                    Some(kind) if !is_shape(kind) => return Err(SceneError::NoShape),
                    Some(_) => {}
                }
            }
        }
        Ok(())
    }

    /// Checks a project being opened once every part of the file is in
    /// (older parts hold a curve or a lattice cage as an empty group, and
    /// let what names one through until a later part gives it back): every
    /// instance shows a shape, only shapes have collision parts or levels
    /// of detail, and every curve's cross-section, boolean and modifier
    /// makes sense.
    pub fn check_opened(&self) -> Result<(), SceneError> {
        self.check_instances(ObjectKind::has_shape)?;
        self.check_profiles()?;
        for (id, _) in self.walk() {
            let Some(object) = self.object(id) else {
                continue;
            };
            if !object.kind.has_shape() {
                if object.mirror.is_some() {
                    return Err(SceneError::History(text!(
                        "an object with no shape has a mirror"
                    )));
                }
                if object.collision == crate::Collision::Parts {
                    return Err(SceneError::History(text!(
                        "an object with no shape has collision parts"
                    )));
                }
                if object.lods.on {
                    return Err(SceneError::History(text!(
                        "an object with no shape has levels of detail"
                    )));
                }
            }
            self.check_booleans(id, &object.booleans)
                .map_err(SceneError::Boolean)?;
            self.check_modifiers(id, &object.modifiers)
                .map_err(SceneError::Modifier)?;
        }
        Ok(())
    }

    /// The project's units (decision 0068).
    pub fn units(&self) -> Units {
        self.units
    }

    /// The same scene measured in `units`, for a new project or one
    /// being opened (not a step to undo: use [`crate::Command::SetUnits`]
    /// for that).
    #[must_use]
    pub fn with_units(mut self, units: Units) -> Self {
        self.units = units;
        self
    }

    /// The project's kit grid (decision 0160).
    pub fn kit_grid(&self) -> crate::KitGrid {
        self.kit_grid
    }

    /// The same scene with kit grid `grid`, for a project being opened
    /// (not a step to undo: use [`crate::Command::SetKitGrid`]).
    #[must_use]
    pub fn with_kit_grid(mut self, grid: crate::KitGrid) -> Self {
        self.kit_grid = grid;
        self
    }

    /// The project's game project folder, if any (decision 0076).
    pub fn export_target(&self) -> Option<&crate::ExportTarget> {
        self.export_target.as_ref()
    }

    /// The project's texture settings (decision 0100).
    pub fn texture(&self) -> crate::TextureSettings {
        self.texture
    }

    /// The same scene with texture settings `texture`, for a project being
    /// opened (not a step to undo: use [`crate::Command::SetTexture`]).
    #[must_use]
    pub fn with_texture(mut self, texture: crate::TextureSettings) -> Self {
        self.texture = texture;
        self
    }

    /// How the project's edits mend the UVs they break (decision 0110).
    pub fn mending(&self) -> crate::MendOptions {
        self.mending
    }

    /// The same scene with mending settings `mending`, for a project being
    /// opened (not a step to undo: use [`crate::Command::SetMending`]).
    #[must_use]
    pub fn with_mending(mut self, mending: crate::MendOptions) -> Self {
        self.mending = mending;
        self
    }

    /// What every shape is worked out with.
    pub(crate) fn eval_context(&self) -> EvalContext {
        EvalContext {
            mending: self.mending,
        }
    }

    /// The project's material graphs (decision 0257).
    pub fn graphs(&self) -> &matgraph::GraphStore {
        &self.graphs
    }

    /// The same scene with the material graphs `graphs`, for a project
    /// being opened (not a step to undo: use [`crate::Command::AddGraph`],
    /// [`crate::Command::SetGraph`] and [`crate::Command::EditGraph`]).
    #[must_use]
    pub fn with_graphs(mut self, graphs: matgraph::GraphStore) -> Self {
        self.graphs = graphs;
        self.share_palettes();
        self.share_trim();
        self
    }

    /// Gives the graphs the painter's palettes (decision 0281), so a
    /// Palette map box colours with what the project holds now.
    fn share_palettes(&mut self) {
        self.graphs
            .set_palettes(graph_palettes(self.paint.palettes()));
    }

    /// Gives the graphs the project's trim rows (decision 0289), so a Trim
    /// sheet box lays its strips where the UV Editor's rows are now.
    fn share_trim(&mut self) {
        self.graphs.set_trim_rows(graph_trim_rows(&self.trim));
    }

    /// The project's unwrap recipes (decision 0246), in the order kept.
    pub fn recipes(&self) -> &[crate::UnwrapRecipe] {
        &self.recipes
    }

    /// The same scene with unwrap recipes `recipes`, for a project being
    /// opened (not a step to undo: use [`crate::Command::SetRecipes`]).
    #[must_use]
    pub fn with_recipes(mut self, recipes: Vec<crate::UnwrapRecipe>) -> Self {
        self.recipes = recipes;
        self
    }

    /// The scripts kept with the project (decision 0307), in the order
    /// kept.
    pub fn scripts(&self) -> &[crate::ProjectScript] {
        &self.scripts
    }

    /// The scripts kept with the project, shared: the same list (by
    /// [`std::sync::Arc::ptr_eq`]) until it changes.
    pub fn scripts_shared(&self) -> std::sync::Arc<[crate::ProjectScript]> {
        self.scripts.clone()
    }

    /// The same scene with the scripts `scripts`, for a project being
    /// opened (not a step to undo: use [`crate::Command::SetScripts`]).
    #[must_use]
    pub fn with_scripts(mut self, scripts: Vec<crate::ProjectScript>) -> Self {
        self.scripts = scripts.into();
        self
    }

    /// The Bake window's settings (decision 0254), as the interface wrote
    /// them: empty for the standard settings. The scene doesn't know what
    /// they mean; it only keeps them, at most [`MAX_BAKE_SETTINGS`] bytes.
    pub fn bake_settings(&self) -> &str {
        &self.bake_settings
    }

    /// The same scene with the Bake window's settings `text`, for a
    /// project being opened. Too long a text is left out (empty).
    #[must_use]
    pub fn with_bake_settings(mut self, text: String) -> Self {
        if text.len() <= MAX_BAKE_SETTINGS {
            self.bake_settings = text;
        }
        self
    }

    /// The project's Unwrap History (decision 0346), oldest first.
    pub fn versions(&self) -> &[crate::UvVersion] {
        &self.versions
    }

    /// The same scene with the Unwrap History `versions`, for a project
    /// being opened (not a step to undo: use
    /// [`crate::Command::SetVersions`]).
    #[must_use]
    pub fn with_versions(mut self, versions: Vec<crate::UvVersion>) -> Self {
        self.versions = versions;
        self
    }

    /// The same scene with object `id`'s smoothing and mirror space set,
    /// for a project being opened (decision 0126; not a step to undo: use
    /// [`crate::Command::SetHardness`] and [`crate::Command::SetMirror`]).
    /// An unknown object or an invalid angle is refused.
    pub fn with_object_settings(
        mut self,
        id: ObjectId,
        hardness: mesh::Hardness,
        mirror_on_object: bool,
    ) -> Result<Self, &'static str> {
        if !crate::object::hardness_is_valid(hardness) {
            return Err(tr(
                "an object's smoothing angle isn't a real number from 0 to 180°",
            ));
        }
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("its object settings name an object that isn't there"))?;
        node.object.hardness = hardness;
        if let Some(mirror) = &mut node.object.mirror {
            mirror.on_object = mirror_on_object;
        }
        Ok(self)
    }

    /// The same scene with object `id`'s collision split into parts or not
    /// (decision 0151), and how, for a project being opened (not a step to
    /// undo: use [`crate::Command::SetCollision`] and
    /// [`crate::Command::SetCollisionParts`]). The settings are clamped; an
    /// unknown object, or parts chosen for one with no shape, is refused.
    pub fn with_collision_parts(
        mut self,
        id: ObjectId,
        chosen: bool,
        options: mesh::convex_parts::ConvexPartsOptions,
    ) -> Result<Self, &'static str> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("its collision parts name an object that isn't there"))?;
        if chosen {
            // An empty group may stand in for a curve a later part of the
            // file gives back; `check_opened` checks again then.
            if !node.object.kind.has_shape() && node.object.kind != ObjectKind::Group {
                return Err(tr("an object with no shape has collision parts"));
            }
            node.object.collision = crate::Collision::Parts;
        }
        node.object.collision_parts = options.clamped();
        Ok(self)
    }

    /// The same scene with object `id`'s outline set (decision 0201), for a
    /// project being opened. An outline out of range, or an unknown object,
    /// is refused.
    pub fn with_outline(
        mut self,
        id: ObjectId,
        outline: crate::Outline,
    ) -> Result<Self, &'static str> {
        if !outline.is_valid() {
            return Err(tr("an object's outline is out of range"));
        }
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("an outline names an object that isn't there"))?;
        node.object.outline = Some(outline);
        Ok(self)
    }

    /// The same scene with object `id`'s levels of detail set (decision
    /// 0155), for a project being opened (not a step to undo: use
    /// [`crate::Command::SetLods`]). The settings are clamped; an unknown
    /// object, or levels on for one with no shape, is refused.
    pub fn with_lods(mut self, id: ObjectId, lods: crate::lod::Lods) -> Result<Self, &'static str> {
        // Changes naming modifiers the object hasn't (yet) are left out.
        let modifiers = self.modifiers(self.modifier_owner(id)).to_vec();
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("its levels of detail name an object that isn't there"))?;
        // An empty group may stand in for a curve a later part of the file
        // gives back; `check_opened` checks again then.
        if lods.on && !node.object.kind.has_shape() && node.object.kind != ObjectKind::Group {
            return Err(tr("an object with no shape has levels of detail"));
        }
        node.object.lods = lods.tidied(&modifiers);
        Ok(self)
    }

    /// The same scene with object `id`'s booleans set (decision 0135), for
    /// a project being opened (not a step to undo: use
    /// [`crate::Command::SetBooleans`]). Booleans that don't make sense
    /// ([`Scene::check_booleans`]) are refused.
    pub fn with_booleans(
        mut self,
        id: ObjectId,
        booleans: Vec<crate::Boolean>,
    ) -> Result<Self, crate::BooleanRefusal> {
        // An empty group may stand in for a curve a later part of the file
        // gives back; `check_opened` checks again then.
        self.check_booleans_where(id, &booleans, |kind| {
            kind.has_shape() || *kind == ObjectKind::Group
        })?;
        if let Some(node) = self.nodes.get_mut(&id) {
            node.object.booleans = booleans;
        }
        Ok(self)
    }

    /// The object `id`, to change while a scene is put together (never
    /// for a change to undo: those go through [`Edit`]s).
    pub(crate) fn object_mut(&mut self, id: ObjectId) -> Option<&mut Object> {
        self.nodes.get_mut(&id).map(|node| &mut node.object)
    }

    /// The same scene with object `id`, stored as a plain mesh, given back
    /// the primitive it was built from (decision 0129: shapes newer than
    /// the oldest file versions are stored as their mesh plus their
    /// settings). Refused for an object that isn't a plain mesh.
    pub fn with_primitive(
        mut self,
        id: ObjectId,
        primitive: crate::Primitive,
    ) -> Result<Self, &'static str> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("a shape's settings name an object that isn't there"))?;
        if !matches!(node.object.kind, crate::ObjectKind::Mesh(_)) {
            return Err(tr("a shape's settings name an object that isn't a mesh"));
        }
        node.object.kind = crate::ObjectKind::Primitive(primitive.clamped());
        self.cache.get_mut().forget(id);
        Ok(self)
    }

    /// The project's texture sets, by material name (decision 0177).
    pub fn paint(&self) -> &paint::PaintStore {
        &self.paint
    }

    /// The same scene with texture sets `paint`, for a project being
    /// opened (not a step to undo: use [`crate::Command::SetTextureSet`]).
    #[must_use]
    pub fn with_paint(mut self, paint: paint::PaintStore) -> Self {
        self.paint = paint;
        self.share_palettes();
        self
    }

    /// The project's trim sheet (decision 0106).
    pub fn trim(&self) -> &crate::TrimSheet {
        &self.trim
    }

    /// The same scene with trim sheet `trim`, for a project being opened
    /// (not a step to undo: use [`crate::Command::SetTrim`]).
    #[must_use]
    pub fn with_trim(mut self, trim: crate::TrimSheet) -> Self {
        self.trim = trim;
        self.share_trim();
        self
    }

    /// The same scene exporting to `target`, for a project being opened
    /// (not a step to undo: use [`crate::Command::SetExportTarget`]).
    #[must_use]
    pub fn with_export_target(mut self, target: Option<crate::ExportTarget>) -> Self {
        self.export_target = target;
        self
    }

    /// The id the next new object will get (for saving).
    pub fn next_object_id(&self) -> u64 {
        self.next_id
    }

    /// How many objects there are, at every level.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether there are no objects at all.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The object with this id, if it exists.
    pub fn object(&self, id: ObjectId) -> Option<&Object> {
        self.nodes.get(&id).map(|n| &n.object)
    }

    /// The materials `id`'s polygons use (decision 0074): its own list,
    /// an instance's original's, or the standard material while there are
    /// none. Empty for an unknown id.
    pub fn material_list(&self, id: ObjectId) -> Vec<crate::Material> {
        let Some(object) = self.object(id) else {
            return Vec::new();
        };
        match object.kind {
            crate::ObjectKind::Instance(source) => self
                .object(source)
                .map_or_else(|| object.material_list(), crate::Object::material_list),
            _ => object.material_list(),
        }
    }

    /// The object's final shape: its base with every recorded edit
    /// applied, from the cache where nothing has changed. `None` for an
    /// object without a shape (a group) or an unknown id.
    pub fn evaluated(&self, id: ObjectId) -> Option<Evaluated> {
        let object = self.object(id)?;
        if let ObjectKind::Instance(source) = object.kind {
            // An instance's original is never an instance itself, so this
            // goes one step at most.
            return self
                .object(source)
                .filter(|o| !matches!(o.kind, ObjectKind::Instance(_)))
                .and_then(|_| self.evaluated(source));
        }
        let profile = self.profile_curve(id);
        self.cache.with(|cache| {
            cache.evaluate_with(
                id,
                &object.kind,
                &object.stack,
                &self.eval_context(),
                profile.as_ref(),
            )
        })
    }

    /// Whether working object `id` out again after a change to its settings
    /// or edits could take long enough to be noticed: a heavy shape, an
    /// edit that took long, or one that lays UVs out by solving.
    pub fn may_take_long(&self, id: ObjectId) -> bool {
        let solves = |layer: &crate::Layer| {
            let mut on = layer.entries.iter().filter(|e| e.enabled);
            layer.enabled && on.any(|e| e.operation.solves_uvs())
        };
        self.cache.with(|cache| cache.may_take_long(id))
            || self
                .object(id)
                .is_some_and(|o| o.stack.layers().iter().any(solves))
    }

    /// The curve a curve object's sweep takes its cross-section from, when
    /// it takes another curve object's (decision 0138): that object's
    /// curve, in its own space.
    pub fn profile_curve(&self, id: ObjectId) -> Option<mesh::curve::Curve> {
        let profile = self.object(id)?.kind.curve()?.solid.profile_object()?;
        Some(self.object(profile)?.kind.curve()?.shape.curve())
    }

    /// Checks that `solid`, for curve object `id`, takes its cross-section
    /// (if from another curve) from a curve object that isn't itself.
    pub fn check_profile(&self, id: ObjectId, solid: &crate::CurveSolid) -> Result<(), SceneError> {
        let Some(profile) = solid.profile_object() else {
            return Ok(());
        };
        if profile == id {
            return Err(SceneError::Curve(crate::curve::PROFILE_ITSELF));
        }
        match self.object(profile).map(|o| &o.kind) {
            Some(ObjectKind::Curve(_)) => Ok(()),
            Some(_) => Err(SceneError::Curve(crate::curve::PROFILE_NOT_A_CURVE)),
            None => Err(SceneError::UnknownObject(profile)),
        }
    }

    /// The same scene with object `id` (stored as an empty group) given
    /// back its curve (decision 0138: older parts of the file hold a curve
    /// as a group), for a project being opened. Refused for an object that
    /// isn't an empty group with no edits.
    pub fn with_curve(
        mut self,
        id: ObjectId,
        curve: crate::CurveObject,
    ) -> Result<Self, &'static str> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or_else(|| tr("a curve names an object that isn't there"))?;
        if node.object.kind != ObjectKind::Group || !node.object.stack.is_empty() {
            return Err(tr("a curve names an object that isn't stored as one"));
        }
        node.object.kind = ObjectKind::Curve(crate::CurveObject {
            solid: curve.solid.clamped(),
            ..curve
        });
        self.cache.get_mut().forget(id);
        Ok(self)
    }

    /// Checks every curve's cross-section names a curve object (for a
    /// scene being opened, once all its curves are in).
    pub fn check_profiles(&self) -> Result<(), SceneError> {
        for id in self.nodes.keys() {
            if let Some(curve) = self.object(*id).and_then(|o| o.kind.curve()) {
                self.check_profile(*id, &curve.solid)?;
            }
        }
        Ok(())
    }

    /// The box around the object's final shape, in its own space, or
    /// `None` without a shape. A primitive with no recorded edits gives
    /// its box without building its mesh.
    pub fn local_bounds(&self, id: ObjectId) -> Option<Bounds> {
        let object = self.object(id)?;
        match &object.kind {
            ObjectKind::Primitive(p) if object.stack.is_empty() => Some(p.bounds()),
            ObjectKind::Group => None,
            // A cage's box is where its points are (decision 0144).
            ObjectKind::Lattice(l) => Bounds::around(l.points().iter().copied()),
            // A curve's line counts too, with its solid if it has one.
            ObjectKind::Curve(c) => {
                let line = c.shape.curve().bounds();
                let solid = self.evaluated(id).and_then(|e| e.mesh.bounds());
                match (line, solid) {
                    (Some(a), Some(b)) => Some(a.union(b)),
                    (a, b) => a.or(b),
                }
            }
            _ => self.evaluated(id)?.mesh.bounds(),
        }
    }

    /// Whether [`crate::Command::MakeEditable`] would change `id`: a
    /// primitive (whose settings become a plain mesh), or a mesh with
    /// edits recorded on it, booleans or modifiers that are on. Not a
    /// group, or a mesh with nothing recorded.
    pub fn can_make_editable(&self, id: ObjectId) -> bool {
        self.object(id).is_some_and(|o| match &o.kind {
            ObjectKind::Primitive(_) | ObjectKind::Instance(_) => true,
            ObjectKind::Mesh(_) => {
                !o.stack.is_empty() || !o.booleans.is_empty() || o.modifiers.iter().any(|m| m.on)
            }
            ObjectKind::Group | ObjectKind::Lattice(_) => false,
            // A curve with a solid bakes into it; a line has nothing to bake.
            ObjectKind::Curve(c) => c.solid != crate::CurveSolid::Line,
        })
    }

    /// What the cache had to work out the last time `id` was evaluated.
    #[cfg(test)]
    pub(crate) fn last_rebuilt(&self, id: ObjectId) -> Option<crate::stack::Rebuilt> {
        self.cache.with(|cache| cache.last_rebuilt(id))
    }

    /// Whether an object with this id exists.
    pub fn contains(&self, id: ObjectId) -> bool {
        self.nodes.contains_key(&id)
    }

    /// The object's parent, or `None` at the top of the tree (or if it
    /// doesn't exist).
    pub fn parent(&self, id: ObjectId) -> Option<ObjectId> {
        self.nodes.get(&id).and_then(|n| n.parent)
    }

    /// The objects directly inside `parent` (the top of the tree for
    /// `None`), in order.
    pub fn children(&self, parent: Option<ObjectId>) -> &[ObjectId] {
        match parent {
            None => &self.roots,
            Some(id) => self.nodes.get(&id).map_or(&[], |n| n.children.as_slice()),
        }
    }

    /// Where the object sits.
    pub fn place(&self, id: ObjectId) -> Option<Place> {
        let parent = self.nodes.get(&id)?.parent;
        let index = self.children(parent).iter().position(|c| *c == id)?;
        Some(Place { parent, index })
    }

    /// Every object, top to bottom as the Objects panel lists them (each
    /// object followed by everything inside it), with how deep it is (0 at
    /// the top of the tree).
    pub fn walk(&self) -> Vec<(ObjectId, usize)> {
        let mut out = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<(ObjectId, usize)> =
            self.roots.iter().rev().map(|id| (*id, 0)).collect();
        while let Some((id, depth)) = stack.pop() {
            out.push((id, depth));
            stack.extend(
                self.children(Some(id))
                    .iter()
                    .rev()
                    .map(|c| (*c, depth + 1)),
            );
        }
        out
    }

    /// Whether `id` is `ancestor` or somewhere inside it.
    pub fn is_inside(&self, id: ObjectId, ancestor: ObjectId) -> bool {
        let mut at = Some(id);
        // Bounded by the number of objects, so a damaged tree can't loop.
        for _ in 0..=self.nodes.len() {
            match at {
                Some(current) if current == ancestor => return true,
                Some(current) => at = self.parent(current),
                None => return false,
            }
        }
        false
    }

    /// `ids` in their order, without those inside another one listed (they
    /// go along with it anyway).
    pub fn topmost(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let listed: BTreeSet<ObjectId> = ids.iter().copied().collect();
        ids.iter()
            .copied()
            .filter(|id| !self.is_inside_any(*id, &listed))
            .collect()
    }

    /// Whether one of `others` (not `id` itself) holds `id`, however deep.
    fn is_inside_any(&self, id: ObjectId, others: &BTreeSet<ObjectId>) -> bool {
        let mut at = self.parent(id);
        // Bounded by the number of objects, so a damaged tree can't loop.
        for _ in 0..=self.nodes.len() {
            match at {
                Some(holder) if holder != id && others.contains(&holder) => return true,
                Some(holder) => at = self.parent(holder),
                None => return false,
            }
        }
        false
    }

    /// Whether the object is seen in the viewport: it and all its parents
    /// are shown.
    pub fn is_shown(&self, id: ObjectId) -> bool {
        let mut at = Some(id);
        for _ in 0..=self.nodes.len() {
            match at.and_then(|i| self.nodes.get(&i)) {
                Some(node) if !node.object.visible => return false,
                Some(node) => at = node.parent,
                None => return at.is_none(),
            }
        }
        false
    }

    /// Where the object is in the world: its transform combined with all
    /// its parents'.
    pub fn world_matrix(&self, id: ObjectId) -> Mat4 {
        let mut matrix = Mat4::IDENTITY;
        let mut at = Some(id);
        for _ in 0..=self.nodes.len() {
            match at.and_then(|i| self.nodes.get(&i)) {
                Some(node) => {
                    matrix = node.object.transform.matrix() * matrix;
                    at = node.parent;
                }
                None => break,
            }
        }
        matrix
    }

    /// Where the object's shape is in the world: its pivot's place
    /// ([`Self::world_matrix`]) with the shape's offset from the pivot
    /// (decision 0068). Drawing, picking, editing points and joining use
    /// it; children sit relative to the pivot instead.
    pub fn shape_matrix(&self, id: ObjectId) -> Mat4 {
        let offset = self
            .nodes
            .get(&id)
            .map_or(Mat4::IDENTITY, |node| node.object.offset.matrix());
        self.world_matrix(id) * offset
    }

    /// The matrices that place an object's mirrored copies, in its shape's
    /// own space (decision 0088): one per combination of its live mirror's
    /// axes, reflecting across the world planes. Empty without a mirror,
    /// or for a shape squashed flat (no way back from the world).
    pub fn mirror_copies(&self, id: ObjectId) -> Vec<Mat4> {
        let Some(mirror) = self.object(id).and_then(|o| o.mirror) else {
            return Vec::new();
        };
        let shape = self.shape_matrix(id);
        if shape.determinant().abs() < 1e-12 {
            return Vec::new();
        }
        let back = shape.inverse();
        // A mirror on the object reflects in its pivot's space (decision
        // 0126): along its own axes, through its pivot and the centre.
        let space = self.mirror_space(id, mirror);
        let Some(from_space) = (space.determinant().abs() >= 1e-12).then(|| space.inverse()) else {
            return Vec::new();
        };
        mesh::mirror::combinations(mirror.axes)
            .into_iter()
            .map(|axes| {
                back * space * mesh::mirror::reflection(axes, mirror.centre) * from_space * shape
            })
            .collect()
    }

    /// The space a live mirror's planes are in: the object's pivot (its
    /// place in the world) for a mirror on the object, the world's
    /// otherwise.
    fn mirror_space(&self, id: ObjectId, mirror: crate::LiveMirror) -> Mat4 {
        if mirror.on_object {
            self.world_matrix(id)
        } else {
            Mat4::IDENTITY
        }
    }

    /// The object's shape before its modifiers (decision 0142): its
    /// final shape (as [`Scene::evaluated`]), cut by its booleans
    /// ([`Scene::cut_shape`], decision 0135), with its live mirror's
    /// copies added and welded at the seam (decision 0088). Without
    /// booleans or a mirror, the same shape. Edits and selections work on
    /// [`Scene::evaluated`]'s shape, whose points and polygons keep their
    /// ids here too unless booleans cut it. What the shape is shown and
    /// exported as is [`Scene::shown_shape`] and
    /// [`Scene::exported_shape`], with its modifiers.
    pub fn unmodified_shape(&self, id: ObjectId) -> Option<std::sync::Arc<mesh::Mesh>> {
        let shape = match self.cut_shape(id) {
            Some(Ok(cut)) => cut,
            _ => self.evaluated(id)?.mesh,
        };
        Some(self.mirrored_shape(id, shape))
    }

    /// `shape` (one of the object's own, such as with hidden polygons
    /// left out) with the object's live mirror's copies added, or `None`
    /// without a mirror.
    pub fn with_mirror(&self, id: ObjectId, shape: &mesh::Mesh) -> Option<mesh::Mesh> {
        let mirror = self.object(id)?.mirror?;
        let copies = self.mirror_copies(id);
        if copies.is_empty() {
            return None;
        }
        let matrix = self.shape_matrix(id);
        let distance = mirror.weld_distance;
        // Where a point is in the mirror's own space (the world, or the
        // pivot's for a mirror on the object), and how stretched that
        // space is, so the weld distance stays in the world's centimetres.
        let space = self.mirror_space(id, mirror);
        let to_space = space.inverse() * matrix;
        let space_scale = stretch_of(space).min_element().max(1e-6);
        let on_seam = |p: glam::Vec3| {
            let at = to_space.transform_point3(p);
            (0..3).any(|a| {
                mirror.axes[a] && (at[a] - mirror.centre[a]).abs() * space_scale <= distance
            })
        };
        // The weld distance is in the world; the shape's own space may be
        // scaled, so the distance is measured there as the world sees it.
        let scale = stretch_of(matrix).max_element().max(1e-6);
        Some(mesh::mirror::with_copies(
            shape,
            &copies,
            on_seam,
            distance / scale,
        ))
    }

    /// The box around everything shown among `ids` and the objects inside
    /// them, in world space, or `None` if none of it has a shape.
    pub fn bounds_of(&self, ids: impl IntoIterator<Item = ObjectId>) -> Option<Bounds> {
        let mut total: Option<Bounds> = None;
        for id in ids {
            for inner in self.subtree(id) {
                if !self.is_shown(inner) {
                    continue;
                }
                let Some(local) = self.local_bounds(inner) else {
                    continue;
                };
                let matrix = self.shape_matrix(inner);
                // A live mirror's copies are part of the object.
                let mut placements = vec![matrix];
                placements.extend(self.mirror_copies(inner).iter().map(|c| matrix * *c));
                for matrix in placements {
                    let Some(world) =
                        Bounds::around(corners(&local).map(|c| matrix.transform_point3(c)))
                    else {
                        continue;
                    };
                    total = Some(match total {
                        Some(t) => t.union(world),
                        None => world,
                    });
                }
            }
        }
        total
    }

    /// The object and everything inside it, top to bottom; empty if it
    /// doesn't exist.
    pub fn subtree(&self, id: ObjectId) -> Vec<ObjectId> {
        let mut out = Vec::new();
        if !self.contains(id) {
            return out;
        }
        let mut seen = BTreeSet::new();
        let mut stack = vec![id];
        while let Some(at) = stack.pop() {
            // Each object is visited once even in a damaged tree.
            if !seen.insert(at) {
                continue;
            }
            out.push(at);
            stack.extend(self.children(Some(at)).iter().rev());
        }
        out
    }

    /// The box around everything shown, or `None` if nothing shown has a
    /// shape.
    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds_of(self.roots.clone())
    }

    /// A name for a new object that no other object has yet: `base`, or
    /// `base 2`, `base 3` and so on.
    pub fn unused_name(&self, base: &str) -> String {
        let taken = |name: &str| self.nodes.values().any(|n| n.object.name == name);
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            // A name and its number ("Cube 2"), through the language
            // layer so a language can write it its own way.
            .map(|n| trf!("{} {}", base, n))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_string())
    }

    /// The materials that are painted and that no object has: what is left
    /// of objects deleted, or of a material taken off its objects. Their
    /// paint stays, as undo brings the objects back.
    pub fn unused_paint(&self) -> Vec<String> {
        let mut unused: std::collections::BTreeSet<String> = self
            .paint
            .sets()
            .map(|(name, _)| name.to_string())
            .collect();
        for (id, _) in self.walk() {
            if unused.is_empty() {
                break;
            }
            // (A group has no surface to show a material on.)
            if (self.object(id)).is_some_and(|o| matches!(o.kind, crate::ObjectKind::Group)) {
                continue;
            }
            for material in self.material_list(id) {
                unused.remove(&material.name);
            }
        }
        unused.into_iter().collect()
    }

    /// `base`, or `base` numbered ("Sphere 2"), as a material name no
    /// object's materials use and no texture set has.
    pub fn unused_material_name(&self, base: &str) -> String {
        let taken = |name: &str| {
            self.paint.set(name).is_some()
                || self
                    .nodes
                    .values()
                    .any(|n| n.object.materials.iter().any(|m| m.name == name))
                || name == crate::Material::standard().name
        };
        if !taken(base) {
            return base.to_string();
        }
        (2..)
            .map(|n| trf!("{} {}", base, n))
            .find(|name| !taken(name))
            .unwrap_or_else(|| base.to_string())
    }

    /// The id the next new object gets.
    pub(crate) fn next_id(&self) -> ObjectId {
        ObjectId(self.next_id)
    }

    /// Makes `edit`, about to be done again, start from the paint as it is
    /// now, if it changes a material's painted layers. What made layers'
    /// pixels are worked out from can be older than what is painted: they
    /// land when they are ready, in between an undo and its redo too
    /// ([`crate::Document::execute_with_last`]). The edit holds the whole
    /// texture set it leaves behind, so where it starts from matters only
    /// for undoing it again.
    pub(crate) fn start_from_now(&self, edit: &mut Edit) {
        if let Edit::SetTextureSet {
            material,
            before: before @ Some(_),
            ..
        } = edit
            && let Some(now) = self.paint.set(material)
        {
            *before = Some(std::sync::Arc::clone(now));
        }
    }

    /// Applies one edit. Fails, changing nothing, if the edit doesn't fit
    /// the scene (which would be a bug in the code that made it).
    pub(crate) fn apply(&mut self, edit: &Edit) -> Result<(), SceneError> {
        match edit {
            Edit::Insert { id, object, place } => {
                if self.nodes.contains_key(id) {
                    return Err(SceneError::History(text!(
                        "an object with that id already exists"
                    )));
                }
                self.check_parent(place.parent)?;
                let siblings = self.children(place.parent).len();
                if place.index > siblings {
                    return Err(SceneError::History(text!(
                        "an object's place no longer exists"
                    )));
                }
                self.nodes.insert(
                    *id,
                    Node {
                        object: object.clone(),
                        parent: place.parent,
                        children: Vec::new(),
                    },
                );
                self.siblings_mut(place.parent)?.insert(place.index, *id);
                self.next_id = self.next_id.max(id.0.saturating_add(1));
                Ok(())
            }
            Edit::Remove { id, place, .. } => {
                let node = self.nodes.get(id).ok_or(SceneError::UnknownObject(*id))?;
                if !node.children.is_empty() {
                    return Err(SceneError::History(text!(
                        "only an empty object can be taken out"
                    )));
                }
                if self.place(*id) != Some(*place) {
                    return Err(SceneError::History(text!("an object is not where it was")));
                }
                self.siblings_mut(place.parent)?.remove(place.index);
                self.nodes.remove(id);
                self.cache.get_mut().forget(*id);
                self.cuts.forget(*id);
                self.stacks.forget(*id);
                self.collisions.forget(*id);
                self.lods.forget(*id);
                Ok(())
            }
            Edit::Relocate { id, from, to } => {
                if self.place(*id) != Some(*from) {
                    return Err(SceneError::History(text!("an object is not where it was")));
                }
                self.check_parent(to.parent)?;
                if to.parent.is_some_and(|p| self.is_inside(p, *id)) {
                    return Err(SceneError::NestedInItself);
                }
                let len_after =
                    self.children(to.parent).len() - usize::from(to.parent == from.parent);
                if to.index > len_after {
                    return Err(SceneError::History(text!(
                        "an object's place no longer exists"
                    )));
                }
                self.siblings_mut(from.parent)?.remove(from.index);
                self.siblings_mut(to.parent)?.insert(to.index, *id);
                if let Some(node) = self.nodes.get_mut(id) {
                    node.parent = to.parent;
                }
                Ok(())
            }
            Edit::Rename { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.name != *before {
                    return Err(SceneError::History(text!("an object's name has changed")));
                }
                node.object.name.clone_from(after);
                Ok(())
            }
            Edit::SetVisible { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.visible != *before {
                    return Err(SceneError::History(text!(
                        "an object's visibility has changed"
                    )));
                }
                node.object.visible = *after;
                Ok(())
            }
            Edit::SetKind { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.kind != *before {
                    return Err(SceneError::History(text!(
                        "an object's settings have changed"
                    )));
                }
                node.object.kind = after.clone();
                Ok(())
            }
            Edit::SetTransform { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.transform != *before {
                    return Err(SceneError::History(text!("an object's place has changed")));
                }
                node.object.transform = *after;
                Ok(())
            }
            Edit::SetHardness { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.hardness != *before {
                    return Err(SceneError::History(text!(
                        "an object's smoothing has changed"
                    )));
                }
                node.object.hardness = *after;
                Ok(())
            }
            Edit::SetCollision { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.collision != *before {
                    return Err(SceneError::History(text!(
                        "an object's collision has changed"
                    )));
                }
                node.object.collision = *after;
                Ok(())
            }
            Edit::SetLods { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.lods != **before {
                    return Err(SceneError::History(text!(
                        "an object's levels of detail have changed"
                    )));
                }
                node.object.lods = (**after).clone();
                Ok(())
            }
            Edit::SetOutline { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.outline != *before {
                    return Err(SceneError::History(text!(
                        "an object's outline has changed"
                    )));
                }
                node.object.outline = *after;
                Ok(())
            }
            Edit::SetCollisionParts { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.collision_parts != *before {
                    return Err(SceneError::History(text!(
                        "an object's collision parts have changed"
                    )));
                }
                node.object.collision_parts = *after;
                Ok(())
            }
            Edit::SetMirror { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.mirror != *before {
                    return Err(SceneError::History(text!("an object's mirror has changed")));
                }
                node.object.mirror = *after;
                Ok(())
            }
            Edit::SetBooleans { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.booleans != *before {
                    return Err(SceneError::History(text!(
                        "an object's booleans have changed"
                    )));
                }
                node.object.booleans.clone_from(after);
                Ok(())
            }
            Edit::SetModifiers { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.modifiers != *before {
                    return Err(SceneError::History(text!(
                        "an object's modifiers have changed"
                    )));
                }
                node.object.modifiers.clone_from(after);
                Ok(())
            }
            Edit::SetMaterials { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.materials != *before {
                    return Err(SceneError::History(text!(
                        "an object's materials have changed"
                    )));
                }
                node.object.materials.clone_from(after);
                Ok(())
            }
            Edit::SetTexture { before, after } => {
                if self.texture != *before {
                    return Err(SceneError::History(text!(
                        "the project's texture settings have changed"
                    )));
                }
                self.texture = *after;
                Ok(())
            }
            Edit::SetMending { before, after } => {
                if self.mending != *before {
                    return Err(SceneError::History(text!(
                        "the project's mending settings have changed"
                    )));
                }
                self.mending = *after;
                Ok(())
            }
            Edit::SetGraph { id, before, after } => {
                if self.graphs.get(*id) != before.as_ref() {
                    return Err(SceneError::History(text!("a material graph has changed")));
                }
                self.graphs.put(*id, after.clone());
                Ok(())
            }
            Edit::SetOwnBox { id, before, after } => {
                if self.graphs.own(id) != before.as_ref() {
                    return Err(SceneError::History(text!(
                        "one of your own boxes has changed"
                    )));
                }
                self.graphs.put_own(id, after.clone());
                Ok(())
            }
            Edit::SetRecipes { before, after } => {
                if self.recipes != *before {
                    return Err(SceneError::History(text!(
                        "the project's unwrap recipes have changed"
                    )));
                }
                self.recipes.clone_from(after);
                Ok(())
            }
            Edit::SetScripts { before, after } => {
                if self.scripts != *before {
                    return Err(SceneError::History(text!(
                        "the project's scripts have changed"
                    )));
                }
                self.scripts = after.clone();
                Ok(())
            }
            Edit::SetVersions { before, after } => {
                if self.versions != *before {
                    return Err(SceneError::History(text!(
                        "the project's Unwrap History has changed"
                    )));
                }
                self.versions.clone_from(after);
                Ok(())
            }
            Edit::SetTextureSet {
                material,
                before,
                after,
            } => {
                if self.paint.set(material) != before.as_ref() {
                    return Err(SceneError::History(text!(
                        "a material's texture set has changed"
                    )));
                }
                self.paint.put(material, after.clone());
                Ok(())
            }
            Edit::SetPalettes { before, after } => {
                if self.paint.palettes() != before.as_slice() {
                    return Err(SceneError::History(text!("the palettes have changed")));
                }
                self.paint.set_palettes(after.clone());
                self.share_palettes();
                Ok(())
            }
            Edit::SetReference { before, after } => {
                if self.paint.reference() != before.as_ref() {
                    return Err(SceneError::History(text!(
                        "the reference picture has changed"
                    )));
                }
                self.paint.set_reference(after.clone());
                Ok(())
            }
            Edit::SetTrim { before, after } => {
                if self.trim != *before {
                    return Err(SceneError::History(text!(
                        "the project's trim sheet has changed"
                    )));
                }
                self.trim.clone_from(after);
                self.share_trim();
                Ok(())
            }
            Edit::SetExportTarget { before, after } => {
                if self.export_target != *before {
                    return Err(SceneError::History(text!(
                        "the project's game project folder has changed"
                    )));
                }
                self.export_target.clone_from(after);
                Ok(())
            }
            Edit::SetKitGrid { before, after } => {
                if self.kit_grid != *before {
                    return Err(SceneError::History(text!(
                        "the project's kit grid has changed"
                    )));
                }
                self.kit_grid = *after;
                Ok(())
            }
            Edit::SetUnits { before, after } => {
                if self.units != *before {
                    return Err(SceneError::History(text!(
                        "the project's units have changed"
                    )));
                }
                self.units = *after;
                Ok(())
            }
            Edit::SetOffset { id, before, after } => {
                let node = self
                    .nodes
                    .get_mut(id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if node.object.offset != *before {
                    return Err(SceneError::History(text!("an object's shape has moved")));
                }
                node.object.offset = *after;
                Ok(())
            }
            Edit::InsertLayer { id, index, layer } => {
                let object = self.shaped_mut(*id)?;
                if *index > object.stack.layers.len() {
                    return Err(SceneError::History(text!(
                        "a layer's place no longer exists"
                    )));
                }
                object.stack.layers.insert(*index, layer.clone());
                Ok(())
            }
            Edit::RemoveLayer { id, index, layer } => {
                let object = self.shaped_mut(*id)?;
                if object.stack.layers.get(*index) != Some(layer) {
                    return Err(SceneError::History(text!("a layer has changed")));
                }
                object.stack.layers.remove(*index);
                Ok(())
            }
            Edit::InsertEntry {
                id,
                layer,
                index,
                entry,
            } => {
                let object = self.shaped_mut(*id)?;
                if object.stack.entry(entry.id).is_some() {
                    return Err(SceneError::History(text!(
                        "an edit with that id already exists"
                    )));
                }
                let Some(layer) = object.stack.layers.get_mut(*layer) else {
                    return Err(SceneError::History(text!("a layer no longer exists")));
                };
                if *index > layer.entries.len() {
                    return Err(SceneError::History(text!(
                        "an edit's place no longer exists"
                    )));
                }
                layer.entries.insert(*index, entry.clone());
                Ok(())
            }
            Edit::RemoveEntry {
                id,
                layer,
                index,
                entry,
            } => {
                let object = self.shaped_mut(*id)?;
                let Some(layer) = object.stack.layers.get_mut(*layer) else {
                    return Err(SceneError::History(text!("a layer no longer exists")));
                };
                if layer.entries.get(*index) != Some(entry) {
                    return Err(SceneError::History(text!("an edit has changed")));
                }
                layer.entries.remove(*index);
                Ok(())
            }
        }
    }

    /// An object with a shape, to change its stack.
    fn shaped_mut(&mut self, id: ObjectId) -> Result<&mut Object, SceneError> {
        let node = self
            .nodes
            .get_mut(&id)
            .ok_or(SceneError::UnknownObject(id))?;
        if !node.object.kind.has_shape() {
            return Err(SceneError::NoShape);
        }
        Ok(&mut node.object)
    }

    fn check_parent(&self, parent: Option<ObjectId>) -> Result<(), SceneError> {
        match parent {
            Some(p) if !self.nodes.contains_key(&p) => Err(SceneError::UnknownObject(p)),
            _ => Ok(()),
        }
    }

    fn siblings_mut(&mut self, parent: Option<ObjectId>) -> Result<&mut Vec<ObjectId>, SceneError> {
        match parent {
            None => Ok(&mut self.roots),
            Some(p) => self
                .nodes
                .get_mut(&p)
                .map(|n| &mut n.children)
                .ok_or(SceneError::UnknownObject(p)),
        }
    }
}

/// The eight corners of a box.
fn corners(b: &Bounds) -> [glam::Vec3; 8] {
    std::array::from_fn(|i| {
        glam::Vec3::new(
            if i & 1 == 0 { b.min.x } else { b.max.x },
            if i & 2 == 0 { b.min.y } else { b.max.y },
            if i & 4 == 0 { b.min.z } else { b.max.z },
        )
    })
}

/// How much an object placed by `world` (its world matrix) is stretched
/// along each of its own axes: its scale on each over the three's
/// average. One on every axis for an object scaled evenly, or one whose
/// scale isn't usable. A bend made on the object keeps its shape as seen
/// by being worked out with this stretch (decision 0081).
pub fn stretch_of(world: Mat4) -> Vec3 {
    let scale = Vec3::new(
        world.x_axis.truncate().length(),
        world.y_axis.truncate().length(),
        world.z_axis.truncate().length(),
    );
    let average = (scale.x + scale.y + scale.z) / 3.0;
    if !(average.is_finite() && average > 1e-6) {
        return Vec3::ONE;
    }
    let stretch = mesh::stretch::usable(scale / average);
    // An even scale is no stretch at all, not one off by rounding.
    if (stretch - Vec3::ONE).abs().max_element() < 1e-5 {
        Vec3::ONE
    } else {
        stretch
    }
}

/// The painter's palettes as material graphs see them (decision 0281).
/// The trim sheet's rows as material graphs see them: from the top
/// (decision 0289), where the scene keeps them from the bottom
/// (decision 0106).
pub(crate) fn graph_trim_rows(trim: &crate::TrimSheet) -> matgraph::TrimRows {
    matgraph::TrimRows::new(trim.rows.iter().map(|r| matgraph::TrimBand {
        name: r.name.clone(),
        from: 1.0 - r.top,
        to: 1.0 - r.bottom,
    }))
}

pub(crate) fn graph_palettes(palettes: &[paint::palette::Palette]) -> matgraph::Palettes {
    matgraph::Palettes::new(palettes.iter().map(|p| matgraph::Palette {
        name: p.name.clone(),
        colours: p.colours.clone(),
    }))
}
