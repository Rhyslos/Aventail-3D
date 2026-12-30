//! Commands: every change a user can make to the scene, each one undoable.

use crate::object::{Object, ObjectId, ObjectKind, Transform};
use crate::stack::{EditId, Entry, Layer, LayerChange, Operation, Stack};
use crate::tree::{Edit, Place, Scene, SceneError};
use glam::Mat4;
use mesh::Primitive;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use words::{text, tr, trf};

mod booleans;
mod curves;
mod graphs;
mod lattices;
mod levels;
mod materials;
mod modifiers;
mod pasting;
mod sculpting;

pub use materials::MaterialRename;

/// A change to the scene. Every change goes through one, so it can be
/// undone and redone.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Adds a new object of `kind` at the top of the Objects panel's
    /// list, named after its kind (with a number if that name is taken).
    /// It becomes the selection.
    Create(ObjectKind),
    /// Adds a ready-made object at `place`. It becomes the selection.
    Insert {
        /// The object.
        object: Object,
        /// Where it goes.
        place: Place,
    },
    /// Adds ready-made objects at the end of the top level, in order, as
    /// one step (importing a file, decision 0071). A name already taken
    /// gets a number. They become the selection.
    InsertMany(Vec<Object>),
    /// Renames an object. Spaces around the name are trimmed; an empty
    /// name is refused.
    Rename {
        /// The object.
        id: ObjectId,
        /// Its new name.
        name: String,
    },
    /// Shows or hides objects (and so everything inside them).
    SetVisible {
        /// The objects.
        ids: Vec<ObjectId>,
        /// Shown (`true`) or hidden.
        visible: bool,
    },
    /// Moves objects, with everything inside them, under `parent` (`None`
    /// for the top of the tree), before the child now at `index` (or at
    /// the end). Moved objects keep their order. An object can't move into
    /// itself or anything inside it.
    Move {
        /// The objects. Any inside another one listed move with it.
        ids: Vec<ObjectId>,
        /// The new parent.
        parent: Option<ObjectId>,
        /// The position among the parent's children, counted before the
        /// move.
        index: usize,
    },
    /// Deletes objects and everything inside them.
    Delete(Vec<ObjectId>),
    /// Puts objects into a new group, which takes the place of the first
    /// of them. The group becomes the selection.
    Group(Vec<ObjectId>),
    /// Takes everything out of the groups among these objects, putting it
    /// where each group was, and deletes the emptied groups. What was
    /// inside becomes the selection. Objects that aren't groups are left
    /// alone; with no group among them, nothing happens.
    Ungroup(Vec<ObjectId>),
    /// Gives primitives new settings (brought within limits first). Every
    /// object listed must be a primitive of the same kind as `primitive`:
    /// a cube's settings can't turn a sphere into a cube.
    SetPrimitive {
        /// The objects.
        ids: Vec<ObjectId>,
        /// Their new settings.
        primitive: Primitive,
    },
    /// Records an edit on top of an object's shape, in its top layer (an
    /// "Edits" layer is made if it has none). The base stays as it was, so
    /// a primitive's settings can still change and the edit replays on the
    /// new shape. Groups have no shape and are refused.
    Record {
        /// The object.
        id: ObjectId,
        /// The edit.
        operation: Operation,
    },
    /// Puts a changed version of a recorded edit in its place: an
    /// extrude's distance changed in the Attributes panel afterwards, say
    /// (decision 0038). Everything recorded above it replays on the new
    /// result.
    ReplaceOperation {
        /// The object.
        id: ObjectId,
        /// Which layer, from the bottom (0).
        layer: usize,
        /// Which operation in the layer, from the first (0).
        index: usize,
        /// The edit to put there.
        operation: Operation,
    },
    /// Switches a recorded edit off (the shape is as if it weren't there)
    /// or on again (decision 0044).
    SetEditEnabled {
        /// The object.
        id: ObjectId,
        /// The edit.
        edit: EditId,
        /// On or off.
        enabled: bool,
    },
    /// Pins a recorded edit (it stays changeable) or unpins it (decision
    /// 0044).
    SetEditPinned {
        /// The object.
        id: ObjectId,
        /// The edit.
        edit: EditId,
        /// Pinned or not.
        pinned: bool,
    },
    /// Moves, turns or scales objects: each gets a new transform, relative
    /// to its parent (decision 0030). A transform with a value that isn't
    /// a number is refused.
    SetTransforms(Vec<(ObjectId, Transform)>),
    /// Moves objects' pivots (their axes) without moving their shapes or
    /// their children (decision 0068): each object gets a new transform,
    /// relative to its parent, and its shape's offset and its children's
    /// transforms change the opposite way. A transform with a value that
    /// isn't a number, or that flattens the object, is refused.
    MovePivots(Vec<(ObjectId, Transform)>),
    /// Changes the project's units (decision 0068): how lengths are shown
    /// and typed. The shapes don't change.
    SetUnits(crate::Units),
    /// Changes the project's kit grid (decision 0160). A step outside
    /// `mesh::MIN_GRID_STEP` to `mesh::MAX_GRID_STEP`, or not a number, is
    /// refused. No shape changes.
    SetKitGrid(crate::KitGrid),
    /// Applies objects' placement (decision 0089): their position,
    /// rotation and/or scale go back to none (0, 0° and 100%) while they
    /// look exactly as before. Their shapes take the change (a recorded
    /// edit placing the whole shape), and the objects inside them stay
    /// where they are. Instances are left alone: their shape is their
    /// original's.
    ApplyTransforms {
        /// The objects.
        ids: Vec<ObjectId>,
        /// What to apply.
        parts: crate::ApplyParts,
    },
    /// Adds an empty edit layer on top of each object with a shape of its
    /// own (decision 0091), named "Edits 2" and so on. New edits go into
    /// it. Groups and instances are left alone.
    AddLayer(Vec<ObjectId>),
    /// Puts sculpting on object `id` (decision 0304): its top layer's
    /// sculpt is replaced when that is a switched-on Sculpt layer;
    /// otherwise a new Sculpt layer holding it is added on top. A stroke
    /// sends one, so it is one undo step. Groups, instances and curves are
    /// refused, as recorded edits are.
    Sculpt {
        /// The object.
        id: ObjectId,
        /// The sculpting.
        sculpt: sculpt::Sculpt,
    },
    /// Remesh for sculpting (decision 0312): object `id`'s shape becomes
    /// `shape` (worked out from its whole stack, and the shapes `joined`
    /// merged into it, as [`crate::Scene::joined_shape`] gives them), its
    /// edit layers go and a fresh, empty Sculpt layer starts on it; the
    /// joined objects are deleted (anything inside them takes their place)
    /// and its materials become `materials` when given. One undo step.
    /// Groups, instances and curves are refused, as sculpting is.
    RemeshForSculpting {
        /// The object.
        id: ObjectId,
        /// Its new shape.
        shape: Arc<mesh::Mesh>,
        /// Its materials, when the joined objects brought their own.
        materials: Option<Vec<crate::Material>>,
        /// The objects merged into it.
        joined: Vec<ObjectId>,
    },
    /// Changes edit layer `index` (from the bottom, 0) of object `id`
    /// (decision 0091).
    ChangeLayer {
        /// The object.
        id: ObjectId,
        /// Which layer, from the bottom (0).
        index: usize,
        /// What to change.
        change: crate::LayerChange,
    },
    /// Removes recorded edit `edit` from object `id` (decision 0092).
    /// The edits after it are made again without it.
    DeleteEdit {
        /// The object.
        id: ObjectId,
        /// The edit.
        edit: EditId,
    },
    /// Freezes object `id`'s edits up to and including `edit` (decision
    /// 0092): the base and those edits are baked into a plain mesh, which
    /// becomes the base, and they are removed, so later edits apply to it
    /// as before and the shape doesn't change. The layers below `edit`'s
    /// go (their edits are all frozen); its own layer keeps the edits after
    /// it. Refused if any of them is kept editable (pinned) or switched
    /// off, or a layer they are in is off.
    Freeze {
        /// The object.
        id: ObjectId,
        /// The last edit to freeze.
        edit: EditId,
    },
    /// Gives objects with a shape a live mirror (decision 0088), changes
    /// it, or takes it away (`None`). Groups are left alone; a mirror
    /// with no axis or numbers out of range is refused.
    SetMirror {
        /// The objects.
        ids: Vec<ObjectId>,
        /// The mirror.
        mirror: Option<crate::LiveMirror>,
    },
    /// Sets where objects' shading breaks (decision 0126): by angle, with
    /// marked hard edges added, or only by the marks. Groups are left
    /// alone; an angle that isn't a real number within 0–180° is refused.
    SetHardness {
        /// The objects.
        ids: Vec<ObjectId>,
        /// How their shading breaks.
        hardness: mesh::Hardness,
    },
    /// Gives objects with a shape a collision shape for game engines
    /// (decision 0078). Groups are left alone.
    SetCollision {
        /// The objects.
        ids: Vec<ObjectId>,
        /// The collision shape.
        collision: crate::Collision,
    },
    /// Changes how objects with a shape are split for *Wrapped in parts*
    /// collision (decision 0151); the settings are clamped. Groups are
    /// left alone.
    SetCollisionParts {
        /// The objects.
        ids: Vec<ObjectId>,
        /// How they are split.
        options: mesh::convex_parts::ConvexPartsOptions,
    },
    /// Gives objects with a shape an outline, changes it, or (with
    /// `None`) takes it away (decision 0201). Groups are left alone; the
    /// width is clamped, and one that isn't a number refused.
    SetOutline {
        /// The objects.
        ids: Vec<ObjectId>,
        /// The outline, or none.
        outline: Option<crate::Outline>,
    },
    /// Changes the levels of detail of objects with a shape (decision
    /// 0155); the settings are clamped. Groups are left alone. Each object
    /// keeps its own levels made by hand (decision 0165: they are set by
    /// [`Command::MakeLevelByHand`]); a level made by hand that is taken
    /// away takes its shape with it. With more than one object, each keeps
    /// its own changes to the modifiers.
    SetLods {
        /// The objects.
        ids: Vec<ObjectId>,
        /// Their levels of detail.
        lods: crate::Lods,
    },
    /// Makes level `level` (0 for Level 1) of object `id`'s levels of
    /// detail by hand (decision 0165): a copy of what it shows becomes a
    /// shape of its own inside the object, edited like any other, which the
    /// level then is. Selects it, so it is edited at once. Refused without
    /// levels of detail on.
    MakeLevelByHand {
        /// The object with the levels.
        id: ObjectId,
        /// Which level, from 0 for Level 1.
        level: usize,
    },
    /// Starts level `level` (0 for Level 1) of object `id`, made by hand,
    /// again from the model as it is now (decision 0165): its shape becomes
    /// what the level would show, its edits gone.
    RestartLevel {
        /// The object with the levels.
        id: ObjectId,
        /// Which level, from 0 for Level 1.
        level: usize,
    },
    /// Changes the project's game project folder (decision 0076), or takes
    /// it away (`None`). A folder path that is empty, too long or has
    /// line breaks is refused.
    SetExportTarget(Option<crate::ExportTarget>),
    /// Changes the project's texture settings (decision 0100): its size
    /// and the texel density aimed for. The UVs don't change.
    SetTexture(crate::TextureSettings),
    /// Changes how the project's edits mend the UVs they break (decision
    /// 0110). Limits outside `uv::mend::LIMITS` are refused. Every shape
    /// is worked out again with the new settings.
    SetMending(crate::MendOptions),
    /// Changes the project's trim sheet (decision 0106): its rows. A sheet
    /// that isn't valid (`TrimSheet::is_valid`) is refused. The UVs don't
    /// change.
    SetTrim(crate::TrimSheet),
    /// Gives the material called `material` the texture set `set`, or
    /// takes its texture set away (`None`) (decision 0177). An empty
    /// material name or a set that isn't sound (`TextureSet::is_valid`)
    /// is refused.
    SetTextureSet {
        /// The material's name.
        material: String,
        /// Its new texture set, or `None` for none.
        set: Option<paint::TextureSet>,
    },
    /// Gives the project the colour palettes `palettes` (decision 0183).
    /// Too many palettes or colours, or too long a name, is refused.
    SetPalettes(Vec<paint::palette::Palette>),
    /// Gives the project the picture to paint by, or takes it away (decision
    /// 0355). One too big, or with too long a name, is refused.
    SetReference(Option<paint::Reference>),
    /// Changes the project's Unwrap History (decision 0346): keeps, names
    /// or deletes versions. A list that isn't valid
    /// (`versions::versions_are_valid`) is refused. The UVs don't change:
    /// going back to a version is recorded edits on each object
    /// (`UvVersion::restore`).
    SetVersions(Vec<crate::UvVersion>),
    /// Adds a material graph (decision 0257), as the project's graph
    /// `Scene::graphs().next_id()`. A graph that isn't sound is refused.
    AddGraph(matgraph::Graph),
    /// Replaces material graph `id` with `graph`, or removes it (`None`).
    SetGraph {
        /// The graph.
        id: matgraph::GraphId,
        /// What it becomes, or `None` to remove it.
        graph: Option<matgraph::Graph>,
    },
    /// Makes one change to material graph `id` (decision 0257), checked
    /// by `matgraph::Graph::apply`; one that can't be made is refused with
    /// its reason and fixes (`SceneError::Graph`).
    EditGraph {
        /// The graph.
        id: matgraph::GraphId,
        /// The change.
        edit: matgraph::GraphEdit,
    },
    /// Adds, replaces or removes (`None`) the project's own box `id`
    /// (decision 0263), checked: a box holding itself (through others
    /// too) is refused, and so is removing one a graph or another own box
    /// still uses. Graphs using a replaced box keep only wires and
    /// settings its plugs and sliders still have.
    SetOwnBox {
        /// Its id.
        id: String,
        /// What it becomes, or `None` to remove it.
        own: Option<matgraph::OwnBox>,
    },
    /// Makes one change to the boxes inside the project's own box `id`
    /// (decision 0263), checked as a graph's change is; every box placed
    /// from it changes with it.
    EditOwnBox {
        /// The own box.
        id: String,
        /// The change inside.
        edit: matgraph::GraphEdit,
    },
    /// Changes the project's unwrap recipes (decision 0246). A list that
    /// isn't valid (`recipe::recipes_are_valid`) is refused.
    SetRecipes(Vec<crate::UnwrapRecipe>),
    /// Changes the scripts kept with the project (decision 0307). A list
    /// that isn't valid (`project_script::scripts_are_valid`) is refused.
    SetScripts(Vec<crate::ProjectScript>),
    /// Gives an object a new list of materials (decision 0074): names
    /// trimmed, at most `mesh::material::MAX_SLOTS`. A list with an empty
    /// name or a colour outside 0 to 1 is refused.
    SetMaterials {
        /// The object.
        id: ObjectId,
        /// Its materials.
        materials: Vec<crate::Material>,
    },
    /// Gives an object's material another name (decision 0335), its paint
    /// coming along: moved, or copied when something else still has the old
    /// name. Where the new name is painted already, the material shows
    /// that paint and its own stays under the old name
    /// ([`Scene::material_rename`](crate::Scene::material_rename) tells
    /// beforehand). An empty name is refused.
    RenameMaterial {
        /// The object.
        id: ObjectId,
        /// Which of its materials.
        slot: usize,
        /// Its new name.
        name: String,
    },
    /// Bakes each shape's base and recorded edits into a plain mesh, which
    /// becomes its new base (its settings are gone; its edits are part of
    /// the mesh). Groups, and meshes with nothing recorded, are left alone.
    /// An instance gets its own copy of its original's shape.
    MakeEditable(Vec<ObjectId>),
    /// Applies each object's live mirror (decision 0126, as Blender's
    /// Apply on a Mirror modifier): the mirrored copies, welded at the
    /// middle, become part of a plain mesh that is its new base (its
    /// edits are baked in too), and the mirror is taken away, so turning
    /// symmetry off later keeps both halves. Objects without a mirror are
    /// left alone.
    ApplyMirror(Vec<ObjectId>),
    /// Pastes objects copied in another project (decision 0268), with
    /// their materials' texture sets, the material graphs and own boxes
    /// those use, and the objects they need, fitted in so nothing clashes
    /// ([`crate::Clipping::plan`]). The chosen objects' copies go at the
    /// end of the top level, placed where they were in the world, and
    /// become the selection.
    Paste(Arc<crate::Clipping>),
    /// Copies objects, with everything inside them, each copy placed just
    /// after its original and named like it (decision 0055). With
    /// `instances`, each shape's copy is an instance of it instead: it
    /// shows the original's shape, and follows its changes. The copies
    /// become the selection.
    Duplicate {
        /// The objects. Any inside another one listed is copied with it.
        ids: Vec<ObjectId>,
        /// Instances rather than independent copies.
        instances: bool,
    },
    /// Moves polygons of a shape into a new plain-mesh object of their
    /// own, placed just after it, in the same place (decision 0055). They
    /// are deleted from the shape as a recorded edit. The new object
    /// becomes the selection.
    SplitOff {
        /// The shape.
        id: ObjectId,
        /// Its polygons to split off.
        faces: Vec<mesh::FaceId>,
        /// Where they were, to find them again (decision 0032).
        anchors: Option<mesh::Anchors>,
    },
    /// Cuts `kept` with `cutters` (decision 0135): a live boolean, worked
    /// out whenever the shape is shown, so moving or editing a cutter
    /// moves the cut. Added to the kept object's last boolean if that is
    /// of the same `kind`, else as a new one. Refused (with a reason) for
    /// a group or an instance, a shape cutting itself, a loop (a cutter
    /// that is cut by the kept shape), or no cutter. The kept object
    /// becomes the selection.
    AddBoolean {
        /// The object cut.
        kept: ObjectId,
        /// The cutters, in order.
        cutters: Vec<ObjectId>,
        /// What they do.
        kind: crate::BooleanKind,
    },
    /// Replaces an object's booleans (decision 0135): to change a kind, or
    /// take a boolean or a cutter away. Checked as [`Command::AddBoolean`]
    /// is; booleans without cutters are left out.
    SetBooleans {
        /// The object cut.
        id: ObjectId,
        /// Its booleans.
        booleans: Vec<crate::Boolean>,
    },
    /// Adds a modifier of `kind` at the end of each object's modifiers
    /// (decision 0142; a Live bevel before any smoothing or Weighted
    /// normals, decision 0149), on and shown in the viewport, its settings brought
    /// within limits. Refused, changing nothing, if any object can't take
    /// it (a group, an instance, too many modifiers).
    AddModifier {
        /// The objects.
        ids: Vec<ObjectId>,
        /// The modifier and its settings.
        kind: crate::ModifierKind,
    },
    /// Changes the modifier at `index` of an object's list (decision
    /// 0142): its settings, its on/off switch or whether the viewport
    /// shows it. It must stay the same kind.
    ChangeModifier {
        /// The object.
        id: ObjectId,
        /// Its place in the list, from the first.
        index: usize,
        /// The modifier as it should be.
        modifier: crate::Modifier,
    },
    /// Takes the modifier at `index` off an object (decision 0142).
    RemoveModifier {
        /// The object.
        id: ObjectId,
        /// Its place in the list, from the first.
        index: usize,
    },
    /// Moves an object's modifier from place `from` to place `to` in its
    /// list (decision 0142): the order they are worked out in.
    MoveModifier {
        /// The object.
        id: ObjectId,
        /// Where it is.
        from: usize,
        /// Where it goes.
        to: usize,
    },
    /// Puts a copy of the modifier at `index` just after it (decision
    /// 0168), with the same settings, under a new id.
    DuplicateModifier {
        /// The object.
        id: ObjectId,
        /// The place of the modifier copied, from the first.
        index: usize,
    },
    /// Bakes the modifiers up to and including the one at `index` into
    /// the shape (decision 0168), as Bake into shape does with all of
    /// them: those that are on and worked become part of the shape and
    /// go; those after `index` stay, worked out on the baked shape.
    BakeModifiersUpTo {
        /// The object.
        id: ObjectId,
        /// The place of the last modifier baked, from the first.
        index: usize,
    },
    /// Changes a curve's points (decision 0138): moves, deletes, makes
    /// smooth or sharp, closes or opens. A ready-made curve becomes points
    /// first. Refused for an object that isn't a curve, or a change that
    /// would leave fewer than two points.
    EditCurve {
        /// The curve.
        id: ObjectId,
        /// The change.
        edit: mesh::curve::CurveEdit,
    },
    /// Gives curves a solid (decision 0138): none (a line), a sweep or a
    /// lathe, with its settings (brought within limits). A sweep's
    /// cross-section from another curve must be a curve object other than
    /// the curve itself.
    SetCurveSolid {
        /// The curves.
        ids: Vec<ObjectId>,
        /// The solid.
        solid: crate::CurveSolid,
    },
    /// Gives ready-made curves new settings (brought within limits), each
    /// of the same kind as `ready`.
    SetReadyCurve {
        /// The curves.
        ids: Vec<ObjectId>,
        /// Their new settings.
        ready: mesh::curve::ReadyCurve,
    },
    /// Joins two curve points that are ends of open curves (decision
    /// 0139): `weld` melts them into one at their middle, else a straight
    /// stretch joins them. On one curve, its two ends: it closes. On two,
    /// the second joins onto the first, which stays (with its settings);
    /// the second is deleted. Refused for points that aren't open ends.
    JoinCurveEnds {
        /// The first curve and its end point.
        first: (ObjectId, mesh::curve::CurvePointId),
        /// The second curve (or the same) and its end point.
        second: (ObjectId, mesh::curve::CurvePointId),
        /// Melt the ends into one, or join them with a stretch.
        weld: bool,
    },
    /// Cuts a curve in pieces at its points `points` (decision 0139): the
    /// curve keeps the first piece, and each other becomes a new curve
    /// object beside it with the same settings, transform and materials.
    /// They become the selection.
    SplitCurve {
        /// The curve.
        id: ObjectId,
        /// Where to cut.
        points: Vec<mesh::curve::CurvePointId>,
    },
    /// Joins shapes into the first of them, which becomes a plain mesh
    /// holding them all where they were; the others are deleted (anything
    /// inside them takes their place) (decision 0055). Groups listed are
    /// left alone. It becomes the selection. When every object listed is a
    /// curve, they join into the first as one curve instead, end to end at
    /// their nearest ends (decision 0139).
    Join(Vec<ObjectId>),
    /// Adds a lattice cage (decision 0144) with `divisions` points along
    /// each side (brought within 2 to 16), fitted round the shapes `ids`,
    /// and gives each of them a Lattice modifier naming it, as one step.
    /// Refused, changing nothing, if any isn't a shape that can take
    /// modifiers. The cage becomes the selection.
    AddLattice {
        /// The shapes.
        ids: Vec<ObjectId>,
        /// Points along each side (X, Y, Z).
        divisions: [u32; 3],
    },
    /// Changes a lattice cage (decision 0144): moves its points, changes
    /// its divisions or interpolation, or puts its points back at rest.
    EditLattice {
        /// The cage.
        id: ObjectId,
        /// The change.
        edit: mesh::lattice::LatticeEdit,
    },
    /// Fits lattice cage `cage` round shape `shape` again (decision 0144):
    /// its points at rest round the shape as the viewport shows it, its
    /// divisions and interpolation kept. Size to kit grid does this for a
    /// cage nobody has changed ([`crate::Scene::cage_fits`]).
    FitCage {
        /// The cage.
        cage: ObjectId,
        /// The shape it bends.
        shape: ObjectId,
    },
}

impl Command {
    /// A short description for the Edit menu, such as "Delete 3 objects".
    pub fn describe(&self, scene: &Scene) -> String {
        if let Some(label) = modifiers::label(scene, self) {
            return label;
        }
        if let Some(label) = lattices::label(self) {
            return label;
        }
        let count = |ids: &[ObjectId]| top_level(scene, ids).len();
        let objects = |n: usize| {
            if n == 1 {
                tr("object").to_string()
            } else {
                trf!("{} {object|objects}", n)
            }
        };
        match self {
            Self::Create(kind) => trf!("Create {}", kind.name().to_lowercase()),
            Self::Insert { object, .. } => trf!("Add {}", object.name),
            Self::InsertMany(list) => match list.as_slice() {
                [one] => trf!("Add {}", one.name),
                many => trf!("Add {} {object|objects}", many.len()),
            },
            Self::Rename { .. } => tr("Rename").into(),
            Self::SetVisible { ids, visible } => {
                if *visible {
                    trf!("Show {}", objects(count(ids)))
                } else {
                    trf!("Hide {}", objects(count(ids)))
                }
            }
            Self::Move { ids, .. } => trf!("Move {}", objects(count(ids))),
            Self::Delete(ids) => trf!("Delete {}", objects(count(ids))),
            Self::Group(ids) => trf!("Group {}", objects(count(ids))),
            Self::SetPrimitive { primitive, .. } => {
                trf!("Change {} settings", primitive.name().to_lowercase())
            }
            Self::Record { operation, .. } => operation.describe(),
            Self::ReplaceOperation { operation, .. } => trf!("Change {}", operation.describe()),
            Self::SetEditEnabled { enabled, .. } => {
                if *enabled {
                    tr("Switch edit on").into()
                } else {
                    tr("Switch edit off").into()
                }
            }
            Self::SetEditPinned { pinned, .. } => {
                if *pinned {
                    tr("Pin edit").into()
                } else {
                    tr("Unpin edit").into()
                }
            }
            Self::SetTransforms(changes) => {
                let ids: Vec<ObjectId> = changes.iter().map(|(id, _)| *id).collect();
                trf!("Transform {}", objects(count(&ids)))
            }
            Self::SetUnits(units) => trf!("Change units to {}", units.name()),
            Self::SetKitGrid(grid) => grid.describe(&scene.kit_grid()),
            Self::SetMaterials { .. } => tr("Change materials").to_string(),
            Self::RenameMaterial { .. } => tr("Rename a material").to_string(),
            Self::ApplyTransforms { parts, .. } => trf!("Apply {}", parts.name()),
            Self::AddLayer(_) => tr("Add edit layer").to_string(),
            Self::Sculpt { .. } => tr("Sculpt").to_string(),
            Self::RemeshForSculpting { .. } => tr("Remesh for sculpting").to_string(),
            Self::DeleteEdit { id, edit } => scene
                .object(*id)
                .and_then(|o| o.stack.entry(*edit))
                .map_or_else(
                    || tr("Delete edit").to_string(),
                    |(_, _, e)| trf!("Delete {}", e.operation.describe().to_lowercase()),
                ),
            Self::Freeze { id, edit } => {
                let n = scene
                    .object(*id)
                    .map_or(0, |o| crate::stack::frozen_count(&o.stack, *edit));
                match n {
                    1 => tr("Freeze 1 edit").to_string(),
                    n => trf!("Freeze {} edits", n),
                }
            }
            Self::ChangeLayer { change, .. } => change.describe().to_string(),
            Self::SetMirror { mirror: None, .. } => tr("Mirror off").to_string(),
            Self::SetMirror { .. } => tr("Mirror").to_string(),
            Self::SetHardness {
                hardness: mesh::Hardness::Marked,
                ..
            } => tr("Smooth by marked edges only").to_string(),
            Self::SetHardness {
                hardness: mesh::Hardness::ByAngle(a),
                ..
            } => trf!("Smooth by angle ({:.0}°)", a),
            Self::SetCollision { collision, .. } => match collision {
                crate::Collision::None => tr("Remove collision").to_string(),
                c => trf!("Collision: {}", c.name().to_lowercase()),
            },
            Self::SetCollisionParts { .. } => tr("Change the collision parts").to_string(),
            Self::SetOutline { outline: None, .. } => tr("Remove an outline").to_string(),
            Self::SetOutline { .. } => tr("Change an outline").to_string(),
            Self::SetLods { .. } => tr("Change the levels of detail").to_string(),
            Self::MakeLevelByHand { level, .. } => trf!("Make level {} by hand", level + 1),
            Self::RestartLevel { level, .. } => {
                trf!("Start level {} again from the model", level + 1)
            }
            Self::SetExportTarget(Some(_)) => tr("Change the game project folder").to_string(),
            Self::SetExportTarget(None) => tr("Clear the game project folder").to_string(),
            Self::SetTexture(_) => tr("Change the texture settings").to_string(),
            Self::SetMending(_) => tr("Change how edits keep UVs").to_string(),
            Self::SetTrim(_) => tr("Change the trim sheet").to_string(),
            Self::SetTextureSet { .. } => tr("Change a texture set").to_string(),
            Self::SetPalettes(_) => tr("Change the palettes").to_string(),
            Self::SetReference(Some(_)) => tr("Bring in a reference picture").to_string(),
            Self::SetReference(None) => tr("Remove the reference picture").to_string(),
            Self::SetVersions(_) => tr("Change the Unwrap History").to_string(),
            Self::SetRecipes(_) => tr("Change the unwrap recipes").to_string(),
            Self::SetScripts(_) => tr("Change the project's scripts").to_string(),
            Self::AddGraph(_) => tr("Add a material graph").to_string(),
            Self::SetGraph { graph: None, .. } => tr("Delete a material graph").to_string(),
            Self::SetGraph { .. } => tr("Change a material graph").to_string(),
            Self::EditGraph { edit, .. } => edit.describe(),
            Self::SetOwnBox { own: None, .. } => tr("Delete your own box").to_string(),
            Self::SetOwnBox { .. } => tr("Change your own box").to_string(),
            Self::EditOwnBox { edit, .. } => edit.describe(),
            Self::MovePivots(changes) => match changes.len() {
                1 => tr("Move pivot").to_string(),
                n => trf!("Move {} pivots", n),
            },
            Self::Duplicate { ids, instances } => {
                let n = count(ids);
                match (instances, n) {
                    (false, _) => trf!("Duplicate {}", objects(n)),
                    (true, 1) => tr("Instance 1 object").into(),
                    (true, n) => trf!("Instance {} {object|objects}", n),
                }
            }
            Self::Paste(clip) => match clip.chosen_count() {
                1 => tr("Paste object").into(),
                n => trf!("Paste {} {object|objects}", n),
            },
            Self::SplitOff { faces, .. } => match faces.len() {
                1 => tr("Split off 1 polygon").into(),
                n => trf!("Split off {} {polygon|polygons}", n),
            },
            Self::Join(ids) => trf!("Join {}", objects(count(ids))),
            Self::AddBoolean { kind, .. } => kind.name().to_string(),
            Self::EditCurve { edit, .. } => curves::describe_edit(edit),
            Self::JoinCurveEnds { weld: true, .. } => tr("Weld curve ends").to_string(),
            Self::JoinCurveEnds { weld: false, .. } => tr("Connect curve ends").to_string(),
            Self::SplitCurve { .. } => tr("Split curve").to_string(),
            Self::SetCurveSolid { solid, .. } => match solid {
                crate::CurveSolid::Line => tr("Curve as a line only").to_string(),
                crate::CurveSolid::Sweep(_) => tr("Sweep").to_string(),
                crate::CurveSolid::Lathe(_) => tr("Lathe").to_string(),
            },
            Self::SetReadyCurve { ready, .. } => {
                trf!("Change {} settings", ready.name().to_lowercase())
            }
            Self::SetBooleans { .. } => tr("Change booleans").to_string(),
            Self::AddModifier { .. }
            | Self::ChangeModifier { .. }
            | Self::RemoveModifier { .. }
            | Self::MoveModifier { .. }
            | Self::DuplicateModifier { .. }
            | Self::BakeModifiersUpTo { .. } => tr("Change modifiers").to_string(),
            Self::AddLattice { .. } | Self::EditLattice { .. } | Self::FitCage { .. } => {
                tr("Lattice").to_string()
            }
            Self::ApplyMirror(ids) => {
                let n = ids
                    .iter()
                    .filter(|id| scene.object(**id).is_some_and(|o| o.mirror.is_some()))
                    .count();
                if n > 1 {
                    trf!("Apply {} mirrors", n)
                } else {
                    tr("Apply mirror").to_string()
                }
            }
            Self::MakeEditable(ids) => {
                let n = ids
                    .iter()
                    .filter(|id| scene.can_make_editable(**id))
                    .count();
                // Named as the menu names it (decision 0126).
                match n {
                    0 | 1 => tr("Bake into shape").to_string(),
                    n => trf!("Bake {} into shape", objects(n)),
                }
            }
            Self::Ungroup(ids) => match groups_among(scene, ids).len() {
                1 => tr("Ungroup").into(),
                n => trf!("Ungroup {} groups", n),
            },
        }
    }
}

/// What carrying out a command did.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Applied {
    /// The edits, in the order they were applied.
    pub(crate) edits: Vec<Edit>,
    /// What should be selected afterwards, if the command picks it.
    pub(crate) select: Option<Vec<ObjectId>>,
}

/// Carries out `command` on `scene`. On failure the scene is left exactly
/// as it was.
pub(crate) fn apply(scene: &mut Scene, command: &Command) -> Result<Applied, SceneError> {
    let mut run = Run {
        scene,
        edits: Vec::new(),
    };
    match run.command(command) {
        Ok(select) => Ok(Applied {
            edits: run.edits,
            select,
        }),
        Err(error) => {
            run.roll_back();
            Err(error)
        }
    }
}

/// A command being carried out: the scene, and the edits made so far.
struct Run<'a> {
    scene: &'a mut Scene,
    edits: Vec<Edit>,
}

impl Run<'_> {
    fn edit(&mut self, edit: Edit) -> Result<(), SceneError> {
        // An object that becomes another kind (a curve baked into a mesh)
        // may no longer be something other objects' modifiers or booleans
        // can read: those are taken off in the same step.
        let changed_kind = match &edit {
            Edit::SetKind { id, before, after }
                if std::mem::discriminant(before) != std::mem::discriminant(after) =>
            {
                Some(*id)
            }
            _ => None,
        };
        self.scene.apply(&edit)?;
        self.edits.push(edit);
        if let Some(id) = changed_kind {
            self.forget_unreadable_sources(id)?;
        }
        Ok(())
    }

    /// Puts `after` in place of `before` (at `layer`, `index`).
    fn swap_entry(
        &mut self,
        id: ObjectId,
        layer: usize,
        index: usize,
        before: Entry,
        after: Entry,
    ) -> Result<(), SceneError> {
        self.edit(Edit::RemoveEntry {
            id,
            layer,
            index,
            entry: before,
        })?;
        self.edit(Edit::InsertEntry {
            id,
            layer,
            index,
            entry: after,
        })
    }

    /// Changes the switches of edit `edit` of object `id` with `change`;
    /// nothing is recorded if they are already so.
    fn change_entry(
        &mut self,
        id: ObjectId,
        edit: EditId,
        change: impl FnOnce(&mut Entry),
    ) -> Result<(), SceneError> {
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        let (layer, index, before) = object
            .stack
            .entry(edit)
            .ok_or(SceneError::History(text!("that edit no longer exists")))?;
        let before = before.clone();
        let mut after = before.clone();
        change(&mut after);
        if after == before {
            return Ok(());
        }
        self.swap_entry(id, layer, index, before, after)
    }

    /// Freezes `id`'s edits up to and including `edit` (decision 0092).
    fn freeze(&mut self, id: ObjectId, edit: EditId) -> Result<(), SceneError> {
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        if matches!(object.kind, ObjectKind::Instance(_)) {
            return Err(SceneError::Instance);
        }
        if !object.kind.has_shape() {
            return Err(SceneError::NoShape);
        }
        let (layer, index, _) = object
            .stack
            .entry(edit)
            .ok_or(SceneError::History(text!("that edit no longer exists")))?;
        let layers = object.stack.layers().to_vec();
        let mut frozen: Vec<Layer> = layers[..layer].to_vec();
        let mut last = layers[layer].clone();
        last.entries.truncate(index + 1);
        frozen.push(last);
        if let Some(problem) = object.stack.freeze_problem(edit) {
            return Err(SceneError::History(problem));
        }
        let context = self.scene.eval_context();
        let shape =
            crate::stack::evaluate_once(&object.kind, &Stack::from_layers(frozen), &context)
                .ok_or(SceneError::NoShape)?;
        let before = object.kind.clone();
        // The frozen edits of `edit`'s own layer, first to last...
        for entry in layers[layer].entries[..=index].iter().cloned() {
            self.edit(Edit::RemoveEntry {
                id,
                layer,
                index: 0,
                entry,
            })?;
        }
        // ...then the layers below it, now all frozen.
        for removed in layers[..layer].iter().cloned() {
            self.edit(Edit::RemoveLayer {
                id,
                index: 0,
                layer: removed,
            })?;
        }
        self.edit(Edit::SetKind {
            id,
            before,
            after: ObjectKind::Mesh(shape.mesh),
        })?;
        self.anchor_edits_again(id)
    }

    /// Records afresh where `id`'s edits are: its base became a plain mesh,
    /// whose points are named after their numbers, no longer after the
    /// edits that made them (decision 0324).
    fn anchor_edits_again(&mut self, id: ObjectId) -> Result<(), SceneError> {
        let Some(object) = self.scene.object(id) else {
            return Ok(());
        };
        let changes = object
            .stack
            .edits_anchored_again(&object.kind, &self.scene.eval_context());
        for (layer, index, after) in changes {
            let before = self
                .scene
                .object(id)
                .and_then(|o| o.stack.layers().get(layer)?.entries.get(index).cloned());
            if let Some(before) = before {
                self.swap_entry(id, layer, index, before, after)?;
            }
        }
        self.anchor_modifiers_again(id)
    }

    /// The same for `id`'s modifiers of chosen points or polygons.
    fn anchor_modifiers_again(&mut self, id: ObjectId) -> Result<(), SceneError> {
        let before = self.scene.modifiers(id).to_vec();
        if !before.iter().any(|m| m.kind.anchors().is_some()) {
            return Ok(());
        }
        let Some(shape) = self.scene.evaluated(id).map(|e| e.mesh) else {
            return Ok(());
        };
        let after = before
            .iter()
            .map(|m| {
                let mut kind = m.kind.found_in(&shape).unwrap_or_else(|| m.kind.clone());
                kind.forget_places();
                crate::modifier::Modifier {
                    kind: kind.anchored_in(&shape),
                    ..m.clone()
                }
            })
            .collect();
        self.replace_modifiers(id, before, after)
    }

    /// Changes layer `index` of object `id` (decision 0091). A change
    /// that changes nothing records nothing.
    fn change_layer(
        &mut self,
        id: ObjectId,
        index: usize,
        change: &LayerChange,
    ) -> Result<(), SceneError> {
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        let layers = object.stack.layers().to_vec();
        let layer = layers
            .get(index)
            .cloned()
            .ok_or(SceneError::History(text!("that layer no longer exists")))?;
        let remove = |index: usize, layer: Layer| Edit::RemoveLayer { id, index, layer };
        let insert = |index: usize, layer: Layer| Edit::InsertLayer { id, index, layer };
        match change {
            LayerChange::SetEnabled(enabled) => {
                if layer.enabled != *enabled {
                    let after = Layer {
                        enabled: *enabled,
                        ..layer.clone()
                    };
                    self.edit(remove(index, layer))?;
                    self.edit(insert(index, after))?;
                }
            }
            LayerChange::Rename(name) => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(SceneError::EmptyName);
                }
                if name.chars().count() > crate::MAX_NAME {
                    return Err(SceneError::LongName);
                }
                if layer.name != name {
                    let after = Layer {
                        name: name.to_string(),
                        ..layer.clone()
                    };
                    self.edit(remove(index, layer))?;
                    self.edit(insert(index, after))?;
                }
            }
            LayerChange::Move { up } => {
                let to = if *up {
                    index + 1
                } else {
                    index.checked_sub(1).ok_or(SceneError::History(text!(
                        "the layer is already at the bottom"
                    )))?
                };
                if to >= layers.len() {
                    return Err(SceneError::History(text!(
                        "the layer is already at the top"
                    )));
                }
                self.edit(remove(index, layer.clone()))?;
                self.edit(insert(to, layer))?;
            }
            LayerChange::MergeDown => {
                let below_index = index.checked_sub(1).ok_or(SceneError::History(text!(
                    "there is no layer below to merge into"
                )))?;
                let below = layers[below_index].clone();
                if !layer.enabled || !below.enabled {
                    return Err(SceneError::History(text!(
                        "switch both layers on before merging them"
                    )));
                }
                // A Sculpt layer holds its sculpting alone (decision 0304).
                if layer.is_sculpt() || below.is_sculpt() {
                    return Err(SceneError::History(text!(
                        "a Sculpt layer can't be merged: it holds only its sculpting"
                    )));
                }
                let mut merged = below.clone();
                merged.entries.extend(layer.entries.iter().cloned());
                self.edit(remove(index, layer))?;
                self.edit(remove(below_index, below))?;
                self.edit(insert(below_index, merged))?;
            }
            LayerChange::Delete => self.edit(remove(index, layer))?,
        }
        Ok(())
    }

    /// Undoes the edits made so far.
    fn roll_back(&mut self) {
        while let Some(edit) = self.edits.pop() {
            // Undoing edits that were just applied cannot fail.
            let _ = self.scene.apply(&edit.inverse());
        }
    }

    /// Applies `parts` of `id`'s placement (decision 0089).
    fn apply_transform(
        &mut self,
        id: ObjectId,
        parts: crate::ApplyParts,
    ) -> Result<(), SceneError> {
        let object = self
            .scene
            .object(id)
            .ok_or(SceneError::UnknownObject(id))?
            .clone();
        // An instance has no shape of its own; a lattice's box is its own
        // space, so its placement stays (decision 0144).
        if matches!(
            object.kind,
            ObjectKind::Instance(_) | ObjectKind::Lattice(_)
        ) {
            return Ok(());
        }
        let before = object.transform;
        let after = parts.kept(before);
        if after == before {
            return Ok(());
        }
        let new = after.matrix();
        if new.determinant().abs() < 1e-12 || !new.is_finite() {
            return Err(SceneError::NotANumber);
        }
        // From the old placement's space into the new one's.
        let shift = new.inverse() * before.matrix();
        self.keep_look_through(id, shift)?;
        if matches!(object.kind, ObjectKind::Curve(_)) {
            // A curve's points take the change (decision 0138).
            self.transform_curve(id, shift * object.offset.matrix())?;
            if object.offset != Transform::default() {
                self.edit(Edit::SetOffset {
                    id,
                    before: object.offset,
                    after: Transform::default(),
                })?;
            }
        } else if object.kind.has_shape() {
            let matrix = shift * object.offset.matrix();
            if !matrix.abs_diff_eq(glam::Mat4::IDENTITY, 1e-6) {
                self.command(&Command::Record {
                    id,
                    operation: Operation::PlaceShape { matrix },
                })?;
            }
            if object.offset != Transform::default() {
                self.edit(Edit::SetOffset {
                    id,
                    before: object.offset,
                    after: Transform::default(),
                })?;
            }
        }
        let children: Vec<(ObjectId, Transform)> = self
            .scene
            .children(Some(id))
            .iter()
            .filter_map(|child| {
                let t = self.scene.object(*child)?.transform;
                Some((*child, Transform::from_matrix(shift * t.matrix())?))
            })
            .collect();
        self.edit(Edit::SetTransform { id, before, after })?;
        for (child, t) in children {
            let before = self
                .scene
                .object(child)
                .ok_or(SceneError::UnknownObject(child))?
                .transform;
            if before != t {
                self.edit(Edit::SetTransform {
                    id: child,
                    before,
                    after: t,
                })?;
            }
        }
        Ok(())
    }

    /// Before `id`'s placement is applied, its pivot's space changing by
    /// `shift`: its live mirror and modifiers given the same change, and its
    /// instances the opposite one, so nothing looks different. Refused
    /// where one of them can't (decision 0325).
    fn keep_look_through(&mut self, id: ObjectId, shift: glam::Mat4) -> Result<(), SceneError> {
        use crate::applying;
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        if !object.kind.has_shape() {
            return Ok(());
        }
        let matrix = shift * object.offset.matrix();
        if matrix.abs_diff_eq(glam::Mat4::IDENTITY, 1e-6) {
            return Ok(());
        }
        let own = object.mirror.filter(|m| m.on_object);
        let mirror = match own {
            Some(m) => Some(m.through(shift).ok_or_else(applying::mirror_refusal)?),
            None => None,
        };
        if let Some(after) = mirror
            && after != object.mirror.unwrap_or(after)
        {
            self.edit(Edit::SetMirror {
                id,
                before: own,
                after: Some(after),
            })?;
        }
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        // The pivot is the origin of its own space, before and after.
        let pivot = object.offset.matrix().inverse().w_axis.truncate();
        let change = applying::ShapeChange::new(matrix, pivot, glam::Vec3::ZERO);
        let through = |kind: &crate::ModifierKind, on: bool| match kind.through(&change) {
            Some(kind) => Ok(kind),
            // One that is off changes nothing now.
            None if !on => Ok(kind.clone()),
            None => Err(applying::modifier_refusal(kind)),
        };
        let before = object.modifiers.clone();
        let after = before
            .iter()
            .map(|m| {
                Ok(crate::Modifier {
                    kind: through(&m.kind, m.on)?,
                    ..m.clone()
                })
            })
            .collect::<Result<Vec<_>, SceneError>>()?;
        let lods = object.lods.clone();
        let mut levels = lods.clone();
        for level in &mut levels.levels {
            for change in &mut level.overrides {
                if let Some(kind) = &change.settings {
                    change.settings = Some(through(kind, lods.on)?);
                }
            }
        }
        if after != before {
            self.replace_modifiers(id, before, after)?;
        }
        if levels != lods {
            self.edit(Edit::SetLods {
                id,
                before: Box::new(lods),
                after: Box::new(levels),
            })?;
        }
        // An instance shows this shape, placed by its own offset.
        let instances: Vec<ObjectId> = self
            .scene
            .walk()
            .into_iter()
            .map(|(i, _)| i)
            .filter(|i| {
                let kind = self.scene.object(*i).map(|o| &o.kind);
                matches!(kind, Some(ObjectKind::Instance(source)) if *source == id)
            })
            .collect();
        for instance in instances {
            let object = self
                .scene
                .object(instance)
                .ok_or(SceneError::UnknownObject(instance))?;
            let before = object.offset;
            let wanted = before.matrix() * matrix.inverse();
            let after = Transform::from_matrix(wanted)
                .filter(|t| {
                    let far = 1e-4 * (1.0 + wanted.w_axis.truncate().length());
                    t.matrix().abs_diff_eq(wanted, far)
                })
                .ok_or_else(applying::instance_refusal)?;
            self.edit(Edit::SetOffset {
                id: instance,
                before,
                after,
            })?;
        }
        Ok(())
    }

    /// Gives `id` the transform `after`, its pivot moving there on its
    /// own: its shape's offset and its children's transforms change the
    /// opposite way, so nothing moves in the world.
    fn move_pivot(&mut self, id: ObjectId, after: Transform) -> Result<(), SceneError> {
        if !after.is_finite() {
            return Err(SceneError::NotANumber);
        }
        let object = self
            .scene
            .object(id)
            .ok_or(SceneError::UnknownObject(id))?
            .clone();
        let parent = self
            .scene
            .parent(id)
            .map_or(glam::Mat4::IDENTITY, |p| self.scene.world_matrix(p));
        let old = parent * object.transform.matrix();
        let new = parent * after.matrix();
        if new.determinant().abs() < 1e-12 {
            return Err(SceneError::NotANumber);
        }
        // From the old pivot's space into the new one's.
        let shift = new.inverse() * old;
        let offset =
            Transform::from_matrix(shift * object.offset.matrix()).ok_or(SceneError::NotANumber)?;
        let children: Vec<(ObjectId, Transform)> = self
            .scene
            .children(Some(id))
            .iter()
            .filter_map(|child| {
                let t = self.scene.object(*child)?.transform;
                Some((*child, Transform::from_matrix(shift * t.matrix())?))
            })
            .collect();
        if object.transform != after {
            self.edit(Edit::SetTransform {
                id,
                before: object.transform,
                after,
            })?;
        }
        if object.offset != offset {
            self.edit(Edit::SetOffset {
                id,
                before: object.offset,
                after: offset,
            })?;
        }
        for (child, t) in children {
            let before = self
                .scene
                .object(child)
                .ok_or(SceneError::UnknownObject(child))?
                .transform;
            if before != t {
                self.edit(Edit::SetTransform {
                    id: child,
                    before,
                    after: t,
                })?;
            }
        }
        Ok(())
    }

    fn place_of(&self, id: ObjectId) -> Result<Place, SceneError> {
        self.scene.place(id).ok_or(SceneError::UnknownObject(id))
    }

    /// Carries out the command; returns what to select, if it decides.
    fn command(&mut self, command: &Command) -> Result<Option<Vec<ObjectId>>, SceneError> {
        match command {
            Command::Create(kind) => {
                let mut object = Object::new(kind.clone());
                object.name = self.scene.unused_name(kind.name());
                // Each model its own texture (decision 0232): while the
                // standard material holds paint (a shape painted on it,
                // maybe deleted since), a new shape gets a material of its
                // own, named after it, so it starts clean instead of
                // showing that paint.
                let standard = crate::Material::standard();
                if matches!(kind, ObjectKind::Primitive(_) | ObjectKind::Mesh(_))
                    && self.scene.paint().set(&standard.name).is_some()
                {
                    object.materials = vec![crate::Material {
                        name: self.scene.unused_material_name(&object.name),
                        ..standard
                    }];
                }
                let id = self.insert(
                    object,
                    Place {
                        parent: None,
                        index: 0,
                    },
                )?;
                Ok(Some(vec![id]))
            }
            Command::Insert { object, place } => {
                if object.name.trim().is_empty() {
                    return Err(SceneError::EmptyName);
                }
                let id = self.insert(object.clone(), *place)?;
                Ok(Some(vec![id]))
            }
            Command::InsertMany(objects) => {
                let mut ids = Vec::with_capacity(objects.len());
                for object in objects {
                    let mut object = object.clone();
                    let base = object.name.trim().to_string();
                    if base.is_empty() {
                        return Err(SceneError::EmptyName);
                    }
                    object.name = self.scene.unused_name(&base);
                    let place = Place {
                        parent: None,
                        index: self.scene.children(None).len(),
                    };
                    ids.push(self.insert(object, place)?);
                }
                Ok(Some(ids))
            }
            Command::Rename { id, name } => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(SceneError::EmptyName);
                }
                if name.chars().count() > crate::MAX_NAME {
                    return Err(SceneError::LongName);
                }
                let before = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?
                    .name
                    .clone();
                if before != name {
                    self.edit(Edit::Rename {
                        id: *id,
                        before,
                        after: name.to_string(),
                    })?;
                }
                Ok(None)
            }
            Command::SetVisible { ids, visible } => {
                for id in existing(self.scene, ids)? {
                    let before = self.scene.object(id).is_some_and(|o| o.visible);
                    if before != *visible {
                        self.edit(Edit::SetVisible {
                            id,
                            before,
                            after: *visible,
                        })?;
                    }
                }
                Ok(None)
            }
            Command::Move { ids, parent, index } => {
                let ids = top_level(self.scene, &existing(self.scene, ids)?);
                self.move_staying(&ids, *parent, *index)?;
                Ok(None)
            }
            Command::Delete(ids) => {
                let top = top_level(self.scene, &existing(self.scene, ids)?);
                // Instances of what goes, that stay themselves, get their
                // own copy of its shape first, so they don't vanish.
                let going: BTreeSet<ObjectId> =
                    top.iter().flat_map(|id| self.scene.subtree(*id)).collect();
                let orphans: Vec<ObjectId> = self
                    .scene
                    .walk()
                    .into_iter()
                    .map(|(id, _)| id)
                    .filter(|id| !going.contains(id))
                    .filter(|id| {
                        self.scene.object(*id).is_some_and(
                            |o| matches!(o.kind, ObjectKind::Instance(s) if going.contains(&s)),
                        )
                    })
                    .collect();
                self.bake_instances(&orphans)?;
                // Deleted cutters stop cutting (decision 0135), and
                // deleted cross-sections give way to round ones (0138).
                self.forget_cutters(&going)?;
                self.forget_profiles(&going)?;
                self.forget_modifier_sources(&going)?;
                // Deleted hand-made levels are made from the model again
                // (decision 0165).
                self.forget_level_shapes(&going)?;
                for id in top {
                    // Empty the object first, last child first, so every
                    // removal is of an object with nothing inside.
                    for inner in self.scene.subtree(id).into_iter().rev() {
                        let object = self
                            .scene
                            .object(inner)
                            .ok_or(SceneError::UnknownObject(inner))?
                            .clone();
                        let place = self.place_of(inner)?;
                        self.edit(Edit::Remove {
                            id: inner,
                            object,
                            place,
                        })?;
                    }
                }
                Ok(Some(Vec::new()))
            }
            Command::Group(ids) => {
                let ids = top_level(self.scene, &existing(self.scene, ids)?);
                let Some(first) = ids.first() else {
                    return Ok(None);
                };
                let place = self.place_of(*first)?;
                let mut group = Object::new(ObjectKind::Group);
                group.name = self.scene.unused_name(ObjectKind::Group.name());
                let group_id = self.insert(group, place)?;
                self.move_staying(&ids, Some(group_id), 0)?;
                Ok(Some(vec![group_id]))
            }
            Command::SetPrimitive { ids, primitive } => {
                let after = ObjectKind::Primitive(primitive.clamped());
                for id in existing(self.scene, ids)? {
                    let before = self
                        .scene
                        .object(id)
                        .ok_or(SceneError::UnknownObject(id))?
                        .kind
                        .clone();
                    match &before {
                        ObjectKind::Primitive(p) if p.kind() == primitive.kind() => {}
                        _ => return Err(SceneError::WrongKind(primitive.name())),
                    }
                    if before != after {
                        self.edit(Edit::SetKind {
                            id,
                            before,
                            after: after.clone(),
                        })?;
                    }
                }
                Ok(None)
            }
            Command::Record { id, operation } => {
                if !operation.numbers_are_real() {
                    return Err(SceneError::NotANumber);
                }
                let object = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                if !object.kind.has_shape() {
                    return Err(SceneError::NoShape);
                }
                if matches!(object.kind, ObjectKind::Instance(_)) {
                    return Err(SceneError::Instance);
                }
                if matches!(object.kind, ObjectKind::Curve(_)) {
                    return Err(SceneError::Curve(crate::curve::RECORD_ON_CURVE));
                }
                // The top switched-on layer, or a new one on top
                // (decision 0091).
                let layer = match object.stack.recording_layer() {
                    Some(layer) => layer,
                    None => {
                        let index = object.stack.layers().len();
                        let layer = Layer::new(object.stack.next_layer_name());
                        self.edit(Edit::InsertLayer {
                            id: *id,
                            index,
                            layer,
                        })?;
                        index
                    }
                };
                let operation = self.scene.anchored(*id, layer, None, operation);
                let stack = self.scene.object(*id).map(|o| &o.stack);
                let index = stack.map_or(0, |s| s.layers()[layer].entries.len());
                let edit = stack.map_or(EditId::from_raw(1), crate::stack::Stack::next_edit_id);
                self.edit(Edit::InsertEntry {
                    id: *id,
                    layer,
                    index,
                    entry: Entry::new(edit, operation),
                })?;
                Ok(None)
            }
            Command::ReplaceOperation {
                id,
                layer,
                index,
                operation,
            } => {
                if !operation.numbers_are_real() {
                    return Err(SceneError::NotANumber);
                }
                let object = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                let before = object
                    .stack
                    .layers()
                    .get(*layer)
                    .and_then(|l| l.entries.get(*index))
                    .cloned()
                    .ok_or(SceneError::History(text!("that edit no longer exists")))?;
                if *before.operation == *operation {
                    return Ok(None);
                }
                // The same edit (id and switches) with new settings.
                let after = Entry {
                    operation: std::sync::Arc::new(self.scene.anchored(
                        *id,
                        *layer,
                        Some(*index),
                        operation,
                    )),
                    ..before.clone()
                };
                self.swap_entry(*id, *layer, *index, before, after)?;
                Ok(None)
            }
            Command::AddLayer(ids) => {
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape()
                        || matches!(object.kind, ObjectKind::Instance(_) | ObjectKind::Curve(_))
                    {
                        continue;
                    }
                    let index = object.stack.layers().len();
                    let layer = Layer::new(object.stack.next_layer_name());
                    self.edit(Edit::InsertLayer {
                        id: *id,
                        index,
                        layer,
                    })?;
                }
                Ok(None)
            }
            Command::RemeshForSculpting {
                id,
                shape,
                materials,
                joined,
            } => self.remesh_for_sculpting(*id, shape, materials.as_deref(), joined),
            Command::Sculpt { id, sculpt } => {
                self.sculpt(*id, sculpt)?;
                Ok(None)
            }
            Command::DeleteEdit { id, edit } => {
                let object = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?;
                let (layer, index, entry) = object
                    .stack
                    .entry(*edit)
                    .ok_or(SceneError::History(text!("that edit no longer exists")))?;
                let entry = entry.clone();
                self.edit(Edit::RemoveEntry {
                    id: *id,
                    layer,
                    index,
                    entry,
                })?;
                Ok(None)
            }
            Command::Freeze { id, edit } => {
                self.freeze(*id, *edit)?;
                Ok(None)
            }
            Command::ChangeLayer { id, index, change } => {
                self.change_layer(*id, *index, change)?;
                Ok(None)
            }
            Command::SetEditEnabled { id, edit, enabled } => {
                self.change_entry(*id, *edit, |e| e.enabled = *enabled)?;
                Ok(None)
            }
            Command::SetEditPinned { id, edit, pinned } => {
                self.change_entry(*id, *edit, |e| e.pinned = *pinned)?;
                Ok(None)
            }
            Command::SetTransforms(changes) => {
                for (id, after) in changes {
                    if !after.is_finite() {
                        return Err(SceneError::NotANumber);
                    }
                    let before = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?
                        .transform;
                    if before != *after {
                        self.edit(Edit::SetTransform {
                            id: *id,
                            before,
                            after: *after,
                        })?;
                    }
                }
                Ok(None)
            }
            Command::SetMaterials { id, materials } => {
                let before = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?
                    .materials
                    .clone();
                let after: Vec<crate::Material> = materials
                    .iter()
                    .map(|m| crate::Material {
                        name: m.name.trim().to_string(),
                        color: m.color,
                    })
                    .collect();
                if after.len() > mesh::material::MAX_SLOTS as usize {
                    return Err(SceneError::TooManyMaterials);
                }
                if !after.iter().all(crate::Material::is_valid) {
                    return Err(SceneError::EmptyName);
                }
                if before != after {
                    self.edit(Edit::SetMaterials {
                        id: *id,
                        before,
                        after,
                    })?;
                }
                Ok(None)
            }
            Command::RenameMaterial { id, slot, name } => {
                self.rename_material(*id, *slot, name)?;
                Ok(None)
            }
            Command::ApplyTransforms { ids, parts } => {
                let ids = existing(self.scene, ids)?;
                // Parents first: their children are placed again as they
                // go, then applied themselves.
                for id in ids {
                    self.apply_transform(id, *parts)?;
                }
                Ok(None)
            }
            Command::SetMirror { ids, mirror } => {
                if mirror.is_some_and(|m| !m.is_valid()) {
                    return Err(SceneError::NotANumber);
                }
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape() || object.mirror == *mirror {
                        continue;
                    }
                    let before = object.mirror;
                    self.edit(Edit::SetMirror {
                        id: *id,
                        before,
                        after: *mirror,
                    })?;
                }
                Ok(None)
            }
            Command::SetHardness { ids, hardness } => {
                if !crate::object::hardness_is_valid(*hardness) {
                    return Err(SceneError::NotANumber);
                }
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape() || object.hardness == *hardness {
                        continue;
                    }
                    let before = object.hardness;
                    self.edit(Edit::SetHardness {
                        id: *id,
                        before,
                        after: *hardness,
                    })?;
                }
                Ok(None)
            }
            Command::SetCollision { ids, collision } => {
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape() || object.collision == *collision {
                        continue;
                    }
                    let before = object.collision;
                    self.edit(Edit::SetCollision {
                        id: *id,
                        before,
                        after: *collision,
                    })?;
                }
                Ok(None)
            }
            Command::SetOutline { ids, outline } => {
                // A width that isn't a number is refused; one out of range
                // is brought into it.
                if outline.is_some_and(|o| !o.width.is_finite()) {
                    return Err(SceneError::NotANumber);
                }
                let outline = &outline.map(|o| crate::Outline {
                    width: o.width.clamp(
                        *crate::Outline::WIDTHS.start(),
                        *crate::Outline::WIDTHS.end(),
                    ),
                    ..o
                });
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape() || object.outline == *outline {
                        continue;
                    }
                    let before = object.outline;
                    self.edit(Edit::SetOutline {
                        id: *id,
                        before,
                        after: *outline,
                    })?;
                }
                Ok(None)
            }
            Command::SetCollisionParts { ids, options } => {
                let options = options.clamped();
                for id in ids {
                    let object = self
                        .scene
                        .object(*id)
                        .ok_or(SceneError::UnknownObject(*id))?;
                    if !object.kind.has_shape() || object.collision_parts == options {
                        continue;
                    }
                    let before = object.collision_parts;
                    self.edit(Edit::SetCollisionParts {
                        id: *id,
                        before,
                        after: options,
                    })?;
                }
                Ok(None)
            }
            Command::SetLods { ids, lods } => {
                self.set_lods(ids, lods)?;
                Ok(None)
            }
            Command::MakeLevelByHand { id, level } => {
                let shape = self.make_level_by_hand(*id, *level)?;
                Ok(Some(vec![shape]))
            }
            Command::RestartLevel { id, level } => {
                self.restart_level(*id, *level)?;
                Ok(None)
            }
            Command::SetExportTarget(target) => {
                if target.as_ref().is_some_and(|t| !t.is_valid()) {
                    return Err(SceneError::EmptyName);
                }
                let before = self.scene.export_target().cloned();
                if before != *target {
                    self.edit(Edit::SetExportTarget {
                        before,
                        after: target.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetTextureSet { material, set } => {
                if material.trim().is_empty() {
                    return Err(SceneError::EmptyName);
                }
                // (Against the set as it is, whose strokes were checked: a
                // long project has too many to look through on every move
                // of the brush.)
                let now = self.scene.paint().set(material).map(|s| &**s);
                if set.as_ref().is_some_and(|s| !s.is_valid_after(now)) {
                    return Err(SceneError::Paint(text!(
                        "a texture set's size or layers are out of range"
                    )));
                }
                let before = self.scene.paint().set(material).cloned();
                let after = set.clone().map(std::sync::Arc::new);
                if before != after {
                    self.edit(Edit::SetTextureSet {
                        material: material.clone(),
                        before,
                        after,
                    })?;
                }
                Ok(None)
            }
            Command::SetPalettes(palettes) => {
                if !paint::PaintStore::palettes_are_valid(palettes) {
                    return Err(SceneError::Paint(text!(
                        "too many palettes or colours, or too long a palette name"
                    )));
                }
                let before = self.scene.paint().palettes().to_vec();
                if before != *palettes {
                    self.edit(Edit::SetPalettes {
                        before,
                        after: palettes.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetReference(reference) => {
                if reference.as_ref().is_some_and(|r| !r.is_valid()) {
                    return Err(SceneError::Paint(text!(
                        "the reference picture is too big, or its name too long"
                    )));
                }
                let before = self.scene.paint().reference().cloned();
                if before != *reference {
                    self.edit(Edit::SetReference {
                        before,
                        after: reference.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetTexture(texture) => {
                if !texture.is_valid() {
                    return Err(SceneError::NotANumber);
                }
                let before = self.scene.texture();
                if before != *texture {
                    self.edit(Edit::SetTexture {
                        before,
                        after: *texture,
                    })?;
                }
                Ok(None)
            }
            Command::SetMending(mending) => {
                if !mending.is_real() {
                    return Err(SceneError::NotANumber);
                }
                let before = self.scene.mending();
                if before != *mending {
                    self.edit(Edit::SetMending {
                        before,
                        after: *mending,
                    })?;
                }
                Ok(None)
            }
            Command::AddGraph(graph) => self.add_graph(graph).map(|()| None),
            Command::SetGraph { id, graph } => self.set_graph(*id, graph.as_ref()).map(|()| None),
            Command::EditGraph { id, edit } => self.edit_graph(*id, edit).map(|()| None),
            Command::SetOwnBox { id, own } => self.set_own_box(id, own.as_ref()).map(|()| None),
            Command::EditOwnBox { id, edit } => self.edit_own_box(id, edit).map(|()| None),
            Command::SetRecipes(list) => {
                if !crate::recipe::recipes_are_valid(list) {
                    return Err(SceneError::Paint(text!(
                        "too many recipes, a recipe without a name or with too long a one, two \
                         with the same name, or too much in one"
                    )));
                }
                let before = self.scene.recipes().to_vec();
                if before != *list {
                    self.edit(Edit::SetRecipes {
                        before,
                        after: list.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetScripts(list) => {
                if !crate::project_script::scripts_are_valid(list) {
                    return Err(SceneError::Paint(text!(
                        "too many scripts, a script without a good file name or with too \
                         much in it, or two with the same name"
                    )));
                }
                let before = self.scene.scripts_shared();
                if *before != **list {
                    self.edit(Edit::SetScripts {
                        before,
                        after: list.clone().into(),
                    })?;
                }
                Ok(None)
            }
            Command::SetVersions(list) => {
                if !crate::versions::versions_are_valid(list) {
                    return Err(SceneError::NotANumber);
                }
                let before = self.scene.versions().to_vec();
                if before != *list {
                    self.edit(Edit::SetVersions {
                        before,
                        after: list.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetTrim(trim) => {
                if !trim.is_valid() {
                    return Err(SceneError::NotANumber);
                }
                let before = self.scene.trim().clone();
                if before != *trim {
                    self.edit(Edit::SetTrim {
                        before,
                        after: trim.clone(),
                    })?;
                }
                Ok(None)
            }
            Command::SetKitGrid(grid) => {
                if !grid.is_valid() {
                    return Err(SceneError::NotANumber);
                }
                let before = self.scene.kit_grid();
                if before != *grid {
                    self.edit(Edit::SetKitGrid {
                        before,
                        after: *grid,
                    })?;
                }
                Ok(None)
            }
            Command::SetUnits(units) => {
                let before = self.scene.units();
                if before != *units {
                    self.edit(Edit::SetUnits {
                        before,
                        after: *units,
                    })?;
                }
                Ok(None)
            }
            Command::MovePivots(changes) => {
                for (id, after) in changes {
                    self.move_pivot(*id, *after)?;
                }
                Ok(None)
            }
            Command::Duplicate { ids, instances } => {
                let mut copies = Vec::new();
                let mut copied = Vec::new();
                let mut names = FreeNames::of(self.scene);
                for id in top_level(self.scene, &existing(self.scene, ids)?) {
                    let place = self.place_of(id)?;
                    let copy = self.copy_tree(
                        id,
                        Place {
                            parent: place.parent,
                            index: place.index + 1,
                        },
                        *instances,
                        &mut names,
                        &mut copied,
                    )?;
                    copies.push(copy);
                }
                self.follow_copied_cutters(&copied)?;
                self.follow_copied_profiles(&copied)?;
                self.follow_copied_sources(&copied)?;
                self.follow_copied_levels(&copied)?;
                Ok(Some(copies))
            }
            Command::Paste(clip) => self.paste(clip),
            Command::SplitOff { id, faces, anchors } => {
                let object = self
                    .scene
                    .object(*id)
                    .ok_or(SceneError::UnknownObject(*id))?
                    .clone();
                if matches!(object.kind, ObjectKind::Instance(_)) {
                    return Err(SceneError::Instance);
                }
                let shape = self.scene.evaluated(*id).ok_or(SceneError::NoShape)?;
                let part = mesh::parts::keep_only(&shape.mesh, faces);
                if part.face_count() == 0 {
                    return Ok(None);
                }
                let mut piece = Object::new(ObjectKind::Mesh(Arc::new(part)));
                piece.name = self.scene.unused_name(&object.name);
                piece.transform = object.transform;
                piece.offset = object.offset;
                piece.visible = object.visible;
                // It looks as it did (its paint goes by its materials'
                // names); what is about the shape as a whole (collision,
                // levels of detail, modifiers) stays with the original.
                piece.materials = object.materials.clone();
                piece.hardness = object.hardness;
                piece.outline = object.outline;
                let place = self.place_of(*id)?;
                self.command(&Command::Record {
                    id: *id,
                    operation: Operation::DeleteElements {
                        points: Vec::new(),
                        edges: Vec::new(),
                        faces: faces.clone(),
                        anchors: anchors.clone(),
                    },
                })?;
                let new = self.insert(
                    piece,
                    Place {
                        parent: place.parent,
                        index: place.index + 1,
                    },
                )?;
                Ok(Some(vec![new]))
            }
            Command::AddBoolean {
                kept,
                cutters,
                kind,
            } => self.add_boolean(*kept, cutters, *kind),
            Command::SetBooleans { id, booleans } => {
                self.set_booleans(*id, booleans.clone())?;
                Ok(None)
            }
            Command::AddModifier { ids, kind } => {
                self.add_modifier(ids, kind)?;
                Ok(None)
            }
            Command::ChangeModifier {
                id,
                index,
                modifier,
            } => {
                self.change_modifier(*id, *index, modifier)?;
                Ok(None)
            }
            Command::RemoveModifier { id, index } => {
                self.remove_modifier(*id, *index)?;
                Ok(None)
            }
            Command::MoveModifier { id, from, to } => {
                self.move_modifier(*id, *from, *to)?;
                Ok(None)
            }
            Command::DuplicateModifier { id, index } => {
                self.duplicate_modifier(*id, *index)?;
                Ok(None)
            }
            Command::BakeModifiersUpTo { id, index } => {
                self.bake_modifiers_up_to(*id, *index)?;
                Ok(None)
            }
            Command::EditCurve { id, edit } => {
                self.edit_curve(*id, edit)?;
                Ok(None)
            }
            Command::SetCurveSolid { ids, solid } => {
                self.set_curve_solid(ids, solid)?;
                Ok(None)
            }
            Command::SetReadyCurve { ids, ready } => {
                self.set_ready_curve(ids, ready)?;
                Ok(None)
            }
            Command::JoinCurveEnds {
                first,
                second,
                weld,
            } => self.join_curve_ends(*first, *second, *weld),
            Command::SplitCurve { id, points } => self.split_curve(*id, points),
            Command::AddLattice { ids, divisions } => self.add_lattice(ids, *divisions),
            Command::EditLattice { id, edit } => {
                self.edit_lattice(*id, edit)?;
                Ok(None)
            }
            Command::FitCage { cage, shape } => {
                self.fit_cage_again(*cage, *shape)?;
                Ok(None)
            }
            Command::Join(ids) if self.all_curves(ids) => self.join_curves(ids),
            Command::Join(ids) => {
                let shapes: Vec<ObjectId> = existing(self.scene, ids)?
                    .into_iter()
                    .filter(|id| self.scene.evaluated(*id).is_some())
                    .collect();
                let Some((&target, others)) = shapes.split_first() else {
                    return Ok(None);
                };
                if others.is_empty() {
                    return Ok(None);
                }
                let (joined, merged) = self
                    .scene
                    .joined_shape(target, others)
                    .ok_or(SceneError::UnknownObject(target))?;
                self.take_look_of_original(target)?;
                if let Some(merged) = merged {
                    let before = self
                        .scene
                        .object(target)
                        .ok_or(SceneError::UnknownObject(target))?
                        .materials
                        .clone();
                    if before != merged {
                        self.edit(Edit::SetMaterials {
                            id: target,
                            before,
                            after: merged,
                        })?;
                    }
                }
                // The target becomes the joined mesh, its edits baked in.
                let object = self
                    .scene
                    .object(target)
                    .ok_or(SceneError::UnknownObject(target))?;
                let before = object.kind.clone();
                let layers = object.stack.layers().to_vec();
                for (index, layer) in layers.into_iter().enumerate().rev() {
                    self.edit(Edit::RemoveLayer {
                        id: target,
                        index,
                        layer,
                    })?;
                }
                self.edit(Edit::SetKind {
                    id: target,
                    before,
                    after: ObjectKind::Mesh(Arc::new(joined)),
                })?;
                self.delete_joined(others)?;
                Ok(Some(vec![target]))
            }
            Command::ApplyMirror(ids) => {
                for id in existing(self.scene, ids)? {
                    let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
                    let Some(mirror) = object.mirror else {
                        continue;
                    };
                    if !object.kind.has_shape() {
                        continue;
                    }
                    // The shape as shown before its modifiers (which stay
                    // live, decision 0142): its edits, cut by its
                    // booleans, and the mirrored copies welded on.
                    let cut = self.cut_result(id).is_some();
                    let Some(shown) = self.scene.unmodified_shape(id) else {
                        continue;
                    };
                    let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
                    let before = object.kind.clone();
                    let layers = object.stack.layers().to_vec();
                    for (index, layer) in layers.into_iter().enumerate().rev() {
                        self.edit(Edit::RemoveLayer { id, index, layer })?;
                    }
                    self.edit(Edit::SetKind {
                        id,
                        before,
                        after: ObjectKind::Mesh(shown),
                    })?;
                    self.edit(Edit::SetMirror {
                        id,
                        before: Some(mirror),
                        after: None,
                    })?;
                    if cut {
                        self.end_booleans(id)?;
                    }
                }
                Ok(None)
            }
            Command::MakeEditable(ids) => {
                for id in existing(self.scene, ids)? {
                    if !self.scene.can_make_editable(id) {
                        continue;
                    }
                    if self.bakes_modifiers(id) {
                        self.bake_with_modifiers(id)?;
                        continue;
                    }
                    let Some(shape) = self.scene.evaluated(id) else {
                        continue;
                    };
                    // Booleans that work are baked in too, and an instance
                    // of a cut shape keeps the cut (decision 0135).
                    let cut = self.scene.cut_shape(id).and_then(Result::ok);
                    let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
                    let before = object.kind.clone();
                    let layers = object.stack.layers().to_vec();
                    // Top layer first, so every removal is of the top one.
                    for (index, layer) in layers.into_iter().enumerate().rev() {
                        self.edit(Edit::RemoveLayer { id, index, layer })?;
                    }
                    let baked = cut.is_some();
                    self.take_look_of_original(id)?;
                    self.edit(Edit::SetKind {
                        id,
                        before,
                        after: ObjectKind::Mesh(cut.unwrap_or_else(|| Arc::clone(&shape.mesh))),
                    })?;
                    if baked {
                        self.end_booleans(id)?;
                    }
                    self.anchor_modifiers_again(id)?;
                }
                Ok(None)
            }
            Command::Ungroup(ids) => {
                existing(self.scene, ids)?;
                let groups = groups_among(self.scene, ids);
                if groups.is_empty() {
                    // Nothing to ungroup: never touch other objects.
                    return Ok(None);
                }
                let mut freed = Vec::new();
                for id in groups {
                    let place = self.place_of(id)?;
                    let children = self.scene.children(Some(id)).to_vec();
                    // Into the group's place, before the group itself.
                    self.move_staying(&children, place.parent, place.index)?;
                    let object = self
                        .scene
                        .object(id)
                        .ok_or(SceneError::UnknownObject(id))?
                        .clone();
                    let place = self.place_of(id)?;
                    self.edit(Edit::Remove { id, object, place })?;
                    freed.extend(children);
                }
                Ok(Some(freed))
            }
        }
    }

    /// Copies `id` and everything inside it to `place`, as plain copies or
    /// (for shapes) instances. Returns the copy's id.
    fn copy_tree(
        &mut self,
        id: ObjectId,
        place: Place,
        instances: bool,
        names: &mut FreeNames,
        copied: &mut Vec<(ObjectId, ObjectId)>,
    ) -> Result<ObjectId, SceneError> {
        let original = self
            .scene
            .object(id)
            .ok_or(SceneError::UnknownObject(id))?
            .clone();
        let mut copy = original.clone();
        copy.name = names.take(&original.name);
        if instances && original.kind.has_shape() {
            // An instance of an instance shows the same original.
            let source = match original.kind {
                ObjectKind::Instance(source) => source,
                _ => id,
            };
            copy.kind = ObjectKind::Instance(source);
            copy.stack = crate::stack::Stack::default();
            // An instance shows its original's cut shape (decision 0135),
            // with its modifiers (decision 0142).
            copy.booleans.clear();
            copy.modifiers.clear();
        }
        let new = self.insert(copy, place)?;
        copied.push((id, new));
        let children = self.scene.children(Some(id)).to_vec();
        for (index, child) in children.into_iter().enumerate() {
            self.copy_tree(
                child,
                Place {
                    parent: Some(new),
                    index,
                },
                instances,
                names,
                copied,
            )?;
        }
        Ok(new)
    }

    /// Bakes `id`'s whole shape as an export gets it (decision 0142): its
    /// edits, booleans, live mirror and the modifiers that are on, into a
    /// plain mesh. The booleans that worked, the mirror and the modifiers
    /// that worked end; modifiers switched off, or that couldn't do their
    /// work, stay.
    fn bake_with_modifiers(&mut self, id: ObjectId) -> Result<(), SceneError> {
        match self.bake_shape_with_modifiers(id)? {
            Some(problems) => self.end_modifiers(id, &problems),
            None => Ok(()),
        }
    }

    /// The part of [`Self::bake_with_modifiers`] that bakes the shape,
    /// leaving the list of modifiers as it is. Returns the modifiers that
    /// couldn't do their work (by place), or `None` when there was no
    /// shape to bake.
    pub(super) fn bake_shape_with_modifiers(
        &mut self,
        id: ObjectId,
    ) -> Result<Option<Vec<(usize, String)>>, SceneError> {
        let cut = self.cut_result(id).is_some();
        let Some(result) = self.scene.final_result(id, crate::Purpose::Export) else {
            return Ok(None);
        };
        self.take_look_of_original(id)?;
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        let before = object.kind.clone();
        let mirror = object.mirror;
        let layers = object.stack.layers().to_vec();
        for (index, layer) in layers.into_iter().enumerate().rev() {
            self.edit(Edit::RemoveLayer { id, index, layer })?;
        }
        self.edit(Edit::SetKind {
            id,
            before,
            after: ObjectKind::Mesh(result.mesh),
        })?;
        if cut {
            self.end_booleans(id)?;
        }
        if mirror.is_some() {
            self.edit(Edit::SetMirror {
                id,
                before: mirror,
                after: None,
            })?;
        }
        Ok(Some(result.problems))
    }

    /// Gives each of `ids` (instances) its own copy of its original's
    /// final shape, as a plain mesh.
    fn bake_instances(&mut self, ids: &[ObjectId]) -> Result<(), SceneError> {
        for id in ids {
            let Some(shape) = self.scene.evaluated(*id) else {
                continue;
            };
            // An instance of a cut shape keeps the cut (decision 0135); of
            // a shape with modifiers, its whole final shape, its own
            // mirror included (decision 0142).
            let with_modifiers = self.bakes_modifiers(*id);
            let shape = if with_modifiers {
                match self.scene.exported_shape(*id) {
                    Some(mesh) => mesh,
                    None => shape.mesh,
                }
            } else {
                match self.scene.cut_shape(*id) {
                    Some(Ok(cut)) => cut,
                    _ => shape.mesh,
                }
            };
            let object = self
                .scene
                .object(*id)
                .ok_or(SceneError::UnknownObject(*id))?;
            let before = object.kind.clone();
            let mirror = object.mirror;
            self.take_look_of_original(*id)?;
            self.edit(Edit::SetKind {
                id: *id,
                before,
                after: ObjectKind::Mesh(shape),
            })?;
            if with_modifiers && mirror.is_some() {
                self.edit(Edit::SetMirror {
                    id: *id,
                    before: mirror,
                    after: None,
                })?;
            }
        }
        Ok(())
    }

    /// Gives instance `id`, about to become a shape of its own, what it
    /// shows of its original's: its materials (decision 0074) and its
    /// smoothing (decision 0126). Nothing for any other object.
    fn take_look_of_original(&mut self, id: ObjectId) -> Result<(), SceneError> {
        let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
        let ObjectKind::Instance(source) = object.kind else {
            return Ok(());
        };
        let Some(source) = self.scene.object(source) else {
            return Ok(());
        };
        let materials = (object.materials.clone(), source.materials.clone());
        let hardness = (object.hardness, source.hardness);
        if materials.0 != materials.1 {
            self.edit(Edit::SetMaterials {
                id,
                before: materials.0,
                after: materials.1,
            })?;
        }
        if hardness.0 != hardness.1 {
            self.edit(Edit::SetHardness {
                id,
                before: hardness.0,
                after: hardness.1,
            })?;
        }
        Ok(())
    }

    fn insert(&mut self, object: Object, place: Place) -> Result<ObjectId, SceneError> {
        let id = self.scene.next_id();
        self.edit(Edit::Insert { id, object, place })?;
        // Booleans naming objects that aren't (or can't be) its cutters
        // here lose them, so the scene always saves and opens again
        // (decision 0135).
        self.keep_usable_cutters(id)?;
        self.keep_usable_profile(id)?;
        self.keep_usable_modifiers(id)?;
        self.keep_usable_levels(id)?;
        Ok(id)
    }

    /// As [`Self::move_into`], but every object stays where it is in the
    /// world: a place counts from the group it is in, so the numbers change
    /// with the group (decision 0331). In or out of a group both stretched
    /// and turned a shape may come to lean, which its own place can't hold;
    /// it is then put as near as a move, a turn and a scale can. A group
    /// flattened to nothing can't be worked back from: there the numbers
    /// stay.
    fn move_staying(
        &mut self,
        ids: &[ObjectId],
        parent: Option<ObjectId>,
        index: usize,
    ) -> Result<(), SceneError> {
        let around = |scene: &Scene, id: Option<ObjectId>| {
            id.map_or(Mat4::IDENTITY, |id| scene.world_matrix(id))
        };
        let before: Vec<(ObjectId, Mat4, Mat4)> = ids
            .iter()
            .map(|id| {
                let group = around(self.scene, self.scene.parent(*id));
                (*id, group, self.scene.world_matrix(*id))
            })
            .collect();
        self.move_into(ids, parent, index)?;
        let now = around(self.scene, parent);
        for (id, was_in, place) in before {
            // Groups that place alike (most groups place nothing): the
            // object keeps its very numbers.
            if was_in == now {
                continue;
            }
            let Some(after) = Transform::placed_in(now, place) else {
                continue;
            };
            let object = self.scene.object(id).ok_or(SceneError::UnknownObject(id))?;
            let before = object.transform;
            if before != after {
                self.edit(Edit::SetTransform { id, before, after })?;
            }
        }
        Ok(())
    }

    /// Moves `ids` (top-level among themselves, in order) under `parent`,
    /// before the child now at `index`, keeping the numbers of their
    /// places.
    fn move_into(
        &mut self,
        ids: &[ObjectId],
        parent: Option<ObjectId>,
        index: usize,
    ) -> Result<(), SceneError> {
        if let Some(p) = parent {
            if !self.scene.contains(p) {
                return Err(SceneError::UnknownObject(p));
            }
            if ids.iter().any(|id| self.scene.is_inside(p, *id)) {
                return Err(SceneError::NestedInItself);
            }
        }
        // The first child at or after `index` that isn't moving: everything
        // moved goes just before it, in order (or at the end, if none).
        let anchor = self
            .scene
            .children(parent)
            .iter()
            .skip(index)
            .find(|c| !ids.contains(c))
            .copied();
        for id in ids {
            let from = self.place_of(*id)?;
            let mut after_removal = self.scene.children(parent).to_vec();
            after_removal.retain(|c| c != id);
            let to_index = anchor
                .and_then(|a| after_removal.iter().position(|c| *c == a))
                .unwrap_or(after_removal.len());
            let to = Place {
                parent,
                index: to_index,
            };
            if to != from {
                self.edit(Edit::Relocate { id: *id, from, to })?;
            }
        }
        Ok(())
    }
}

/// Names for many new objects made in one go: each as
/// [`Scene::unused_name`] gives it, without looking through every object
/// for each.
struct FreeNames {
    taken: HashSet<String>,
    /// The number each name was last given, plus one: those before are
    /// taken, as names only get added.
    next: HashMap<String, u64>,
}

impl FreeNames {
    fn of(scene: &Scene) -> Self {
        let name = |(id, _)| scene.object(id).map(|o| o.name.clone());
        Self {
            taken: scene.walk().into_iter().filter_map(name).collect(),
            next: HashMap::new(),
        }
    }

    /// `base`, or `base 2`, `base 3` and so on, now taken.
    fn take(&mut self, base: &str) -> String {
        let mut name = base.to_string();
        let from = self.next.get(base).copied().unwrap_or(2);
        for n in from.. {
            if !self.taken.contains(&name) {
                break;
            }
            // As `Scene::unused_name` writes it.
            name = trf!("{} {}", base, n);
            self.next.insert(base.to_string(), n + 1);
        }
        self.taken.insert(name.clone());
        name
    }
}

/// `ids` without repeats, in tree order, failing if any doesn't exist.
fn existing(scene: &Scene, ids: &[ObjectId]) -> Result<Vec<ObjectId>, SceneError> {
    if let Some(missing) = ids.iter().find(|id| !scene.contains(**id)) {
        return Err(SceneError::UnknownObject(*missing));
    }
    Ok(in_tree_order(scene, ids))
}

/// The groups among `ids`, in tree order, leaving out any inside another
/// group listed (ungrouping the outer one frees them first).
pub(crate) fn groups_among(scene: &Scene, ids: &[ObjectId]) -> Vec<ObjectId> {
    let groups: Vec<ObjectId> = ids
        .iter()
        .copied()
        .filter(|id| {
            scene
                .object(*id)
                .is_some_and(|o| o.kind == ObjectKind::Group)
        })
        .collect();
    top_level(scene, &groups)
}

/// `ids` in tree order, leaving out any that sit inside another one listed
/// (those go along with it anyway). Unknown ids are left out.
pub(crate) fn top_level(scene: &Scene, ids: &[ObjectId]) -> Vec<ObjectId> {
    scene.topmost(&in_tree_order(scene, ids))
}

/// Those of `ids` that exist, once each, in tree order.
fn in_tree_order(scene: &Scene, ids: &[ObjectId]) -> Vec<ObjectId> {
    let wanted: BTreeSet<ObjectId> = ids.iter().copied().collect();
    scene
        .walk()
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| wanted.contains(id))
        .collect()
}
