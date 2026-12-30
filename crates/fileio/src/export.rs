//! Getting a scene ready for an exported file
//! ([decision 0071](../../../docs/decisions/0071-obj-export-and-import.md)):
//! which objects go, their shapes as polygons (or triangles) with the
//! shading normals seen on screen, in the file's units and up axis.
//!
//! Every format writer (OBJ, and glTF later) starts from the
//! [`ExportedObject`]s made here, so they all agree on what is exported.
//!
//! **Space.** The scene is in centimetres with Z up. A file is in metres
//! or centimetres ([`FileUnits`]) with Y or Z up ([`UpAxis`]): Y up turns
//! the scene so its Z becomes the file's Y (a point at (x, y, z) goes to
//! (x, z, -y)), so models arrive standing upright in Godot, Unity and
//! Substance Painter ([decision 0012](../../../docs/decisions/0012-z-up-axes.md)).
//!
//! **Points stay shared.** Each object's points are listed once, and each
//! polygon corner names its point, its normal and its UV (if the shape
//! has UVs), so a smooth surface stays one connected piece in the file.
//!
//! **Materials** ([decision 0074](../../../docs/decisions/0074-material-slots.md)).
//! Each polygon carries its object's material slot; each object carries
//! its list of materials (an instance its original's). In a file,
//! materials of the same name are one material ([`file_materials`]).

use crate::writing::{Source, write_together};
pub(crate) use collision::part_objects;
pub use frames::Frames;
use glam::{Mat4, Vec2, Vec3};
pub use lods::{ExportLevel, LevelMark};
pub(crate) use lods::{level_objects, marks as level_marks};
use mesh::{AttributeElement, FaceId, Hardness, Mesh, Value};
use scene::{Document, Material, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use words::{text, tr, trf};

pub use crate::stl::PrintUnits;

/// The units an exported file's lengths are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub enum FileUnits {
    /// Metres: what Godot, Unity, glTF and Substance Painter expect.
    #[default]
    Metres,
    /// Centimetres: what Unreal Engine expects in an OBJ.
    Centimetres,
}

impl FileUnits {
    /// How many file units one centimetre is.
    pub fn per_centimetre(self) -> f32 {
        match self {
            Self::Metres => 0.01,
            Self::Centimetres => 1.0,
        }
    }
}

/// Which way is up in an exported file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub enum UpAxis {
    /// Y up: Godot, Unity, glTF, Substance Painter and most OBJ readers.
    #[default]
    Y,
    /// Z up, as in the app: Blender's and 3ds Max's own axes.
    Z,
}

/// Which objects an export takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub enum ExportWhat {
    /// Every shape that is shown.
    #[default]
    Everything,
    /// The selected objects and the objects inside them, if shown.
    Selected,
}

/// How a scene is exported.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExportOptions {
    /// Which objects.
    pub what: ExportWhat,
    /// The file's units.
    pub units: FileUnits,
    /// The file's up axis.
    pub up: UpAxis,
    /// Where the shading breaks for every object, or (`None`, the
    /// standard) each object's own smoothing, as the viewport shows it
    /// (decisions 0071 and 0126).
    pub hardness: Option<Hardness>,
    /// Whether polygons are cut into triangles, the same way the viewport
    /// cuts them, so a bake matches the game.
    pub triangulate: bool,
    /// Whether objects' names carry Godot's collision hints (`-col`,
    /// `-convcol`, and a `-convcolonly` box; decision 0078). glTF only.
    pub godot_names: bool,
    /// Whether objects with levels of detail get each level beside them
    /// as an object of its own, `name_LOD1` and on (decision 0155).
    pub lod_levels: bool,
    /// How painted textures go out (decision 0204): PNG, TGA or not at
    /// all. glTF always takes PNG inside.
    pub textures: TextureFormat,
    /// How many texels each texture's colour is spread past its UV
    /// pieces (decision 0204).
    pub padding: u32,
    /// What goes beside the file of the realism channels (decision
    /// 0208): glTF holds its own maps inside whatever this says.
    pub packing: ChannelPacking,
    /// Whether normal maps beside the file point green down (DirectX, as
    /// Unreal Engine wants) rather than up (decision 0211). A glTF's own
    /// is always green up.
    pub green_down: bool,
    /// Pixel art (decision 0287): a glTF's textures are read crisp, with
    /// no smoothing between texels (nearest, with smaller copies far
    /// away), which Godot, Unity's glTFast and other readers take from
    /// the file. Other files can't say so.
    pub crisp: bool,
    /// The units an STL file's lengths are in (decision 0298): STL says
    /// nothing about units, and slicers read millimetres.
    pub print_units: PrintUnits,
    /// Whether an STL file's shapes are merged into one solid with a
    /// boolean union first (decision 0298), on copies: the scene is never
    /// changed. Only for more than one shape.
    pub merge: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            what: ExportWhat::Everything,
            units: FileUnits::Metres,
            up: UpAxis::Y,
            hardness: None,
            triangulate: false,
            godot_names: false,
            lod_levels: false,
            textures: TextureFormat::Png,
            padding: textures::STANDARD_PADDING,
            packing: ChannelPacking::Standard,
            green_down: false,
            crisp: false,
            print_units: PrintUnits::Millimetres,
            merge: true,
        }
    }
}

impl ExportOptions {
    /// The change from the scene's space (centimetres, Z up) to the file's.
    pub fn to_file(&self) -> Mat4 {
        let scale = Mat4::from_scale(Vec3::splat(self.units.per_centimetre()));
        match self.up {
            UpAxis::Z => scale,
            // (x, y, z) → (x, z, -y): a turn of -90° around X.
            UpAxis::Y => Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2) * scale,
        }
    }
}

/// The kinds of file the app exports to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub enum ExportFormat {
    /// Binary glTF (`.glb`): Godot's and Substance Painter's favourite,
    /// with each object at its pivot (decision 0072).
    #[default]
    Glb,
    /// OBJ (`.obj`): plain text, read by almost every 3D program.
    Obj,
    /// Binary STL (`.stl`) for 3D printing (decision 0298): triangles
    /// only, Z up, in the print units chosen.
    Stl,
}

impl ExportFormat {
    /// Every format, in the order the Export window lists them.
    pub const ALL: [Self; 3] = [Self::Glb, Self::Obj, Self::Stl];

    /// Its name, as listed.
    pub fn name(self) -> &'static str {
        match self {
            Self::Glb => "glTF",
            Self::Obj => "OBJ",
            Self::Stl => "STL",
        }
    }

    /// Its file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Obj => "obj",
            Self::Stl => "stl",
        }
    }

    /// Whether the format fixes the units, up axis and triangles itself,
    /// whatever the Export window says: glTF does (metres, Y up), and STL
    /// (Z up, in its own print units).
    pub fn fixes_space(self) -> bool {
        self != Self::Obj
    }

    /// `options` as this format writes them: for glTF, metres, Y up and
    /// triangles; for STL, the scene's own centimetres and Z up (the
    /// writer turns them into the print units), triangles, and nothing
    /// but shapes (no textures, levels of detail or Godot's names).
    pub fn options(self, options: &ExportOptions) -> ExportOptions {
        match self {
            Self::Glb => ExportOptions {
                units: FileUnits::Metres,
                up: UpAxis::Y,
                triangulate: true,
                ..*options
            },
            Self::Obj => *options,
            Self::Stl => ExportOptions {
                units: FileUnits::Centimetres,
                up: UpAxis::Z,
                triangulate: true,
                godot_names: false,
                lod_levels: false,
                textures: TextureFormat::None,
                ..*options
            },
        }
    }
}

/// Ready-made export settings for where a model is going
/// ([decision 0075](../../../docs/decisions/0075-export-presets.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExportPreset {
    /// Godot: glTF, each object at its pivot (metres, Y up, triangles).
    Godot,
    /// Unity: glTF too, read through Unity's glTFast package.
    Unity,
    /// Unreal Engine: glTF too (Unreal turns metres into its centimetres).
    UnrealEngine,
    /// Substance Painter: OBJ in metres, Y up, cut into triangles the
    /// viewport's way, its materials becoming texture sets.
    SubstancePainter,
    /// 3D printing: binary STL, Z up, in the print units chosen
    /// (millimetres as standard), for a slicer (decision 0298).
    Printing,
}

/// The settings a preset chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetSettings {
    /// The kind of file.
    pub format: ExportFormat,
    /// The file's units.
    pub units: FileUnits,
    /// The file's up axis.
    pub up: UpAxis,
    /// Whether polygons are cut into triangles.
    pub triangulate: bool,
    /// Whether names carry Godot's collision hints.
    pub godot_names: bool,
    /// What of the realism channels goes beside the file (decision
    /// 0208): Unity's mask map for Unity, an ORM for Unreal Engine,
    /// else only the file's own.
    pub packing: ChannelPacking,
    /// Whether normal maps beside the file point green down (Unreal
    /// Engine; decision 0211).
    pub green_down: bool,
}

impl ExportPreset {
    /// Every preset, in the order the Export window lists them.
    pub const ALL: [Self; 5] = [
        Self::Godot,
        Self::Unity,
        Self::UnrealEngine,
        Self::SubstancePainter,
        Self::Printing,
    ];

    /// Its name, as listed.
    pub fn name(self) -> &'static str {
        tr(match self {
            Self::Godot => text!("Godot"),
            Self::Unity => text!("Unity"),
            Self::UnrealEngine => text!("Unreal Engine"),
            Self::SubstancePainter => text!("Substance Painter"),
            Self::Printing => text!("3D printing"),
        })
    }

    /// What it is for and what it chooses, in a sentence.
    pub fn description(self) -> &'static str {
        tr(match self {
            Self::Godot => text!(
                "glTF, each object at its pivot, in metres with Y up: drop it into the Godot \
                 project and it imports by itself"
            ),
            Self::Unity => text!(
                "glTF, each object at its pivot, in metres with Y up: Unity reads it once its \
                 glTFast package is installed"
            ),
            Self::UnrealEngine => text!(
                "glTF, each object at its pivot, in metres with Y up: Unreal Engine 5 reads it \
                 and turns it into its centimetres and Z up"
            ),
            Self::SubstancePainter => text!(
                "OBJ in metres with Y up, cut into the viewport's triangles so the bake \
                 matches the game; each material becomes a texture set"
            ),
            Self::Printing => text!(
                "STL for a slicer, in millimetres with Z up: only the shapes, which can be \
                 merged into one solid first"
            ),
        })
    }

    /// Whether it is for a game engine (not for a texturing program).
    pub fn is_engine(self) -> bool {
        !matches!(self, Self::SubstancePainter | Self::Printing)
    }

    /// The settings it chooses.
    pub fn settings(self) -> PresetSettings {
        match self {
            Self::Godot | Self::Unity | Self::UnrealEngine => PresetSettings {
                format: ExportFormat::Glb,
                units: FileUnits::Metres,
                up: UpAxis::Y,
                triangulate: true,
                godot_names: self == Self::Godot,
                packing: match self {
                    Self::Unity => ChannelPacking::UnityMask,
                    Self::UnrealEngine => ChannelPacking::Orm,
                    _ => ChannelPacking::Standard,
                },
                green_down: self == Self::UnrealEngine,
            },
            Self::Printing => PresetSettings {
                format: ExportFormat::Stl,
                units: FileUnits::Centimetres,
                up: UpAxis::Z,
                triangulate: true,
                godot_names: false,
                packing: ChannelPacking::Standard,
                green_down: false,
            },
            Self::SubstancePainter => PresetSettings {
                format: ExportFormat::Obj,
                units: FileUnits::Metres,
                up: UpAxis::Y,
                triangulate: true,
                godot_names: false,
                packing: ChannelPacking::Standard,
                green_down: false,
            },
        }
    }
}

/// What an export wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExportSummary {
    /// How many objects.
    pub objects: usize,
    /// How many triangles they make in a game engine.
    pub triangles: usize,
    /// How many materials (by name) they use.
    pub materials: usize,
}

/// The files an export makes: the one asked for, and any that go beside
/// it (an OBJ's `.mtl` file of materials).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportFiles {
    /// The file asked for.
    pub main: Vec<u8>,
    /// Files beside it: each one's name and bytes.
    pub beside: Vec<(String, Vec<u8>)>,
    /// What they hold.
    pub summary: ExportSummary,
    /// The painted textures written, for the budget report (decision
    /// 0204).
    pub textures: Vec<TextureReport>,
}

/// Why an export didn't happen, in plain words.
#[derive(Debug)]
pub enum ExportError {
    /// Nothing to export: no shown shapes (or none selected).
    Nothing,
    /// The file couldn't be written.
    Io(std::io::Error),
    /// The shapes couldn't be merged into one solid for an STL file
    /// (decision 0298): the shape that stopped it, if one did, and why.
    Merge {
        /// The shape's name, if one shape stopped it.
        shape: Option<String>,
        /// Why, from the boolean.
        why: booleans::Problem,
    },
    /// More triangles than an STL file can count (over four billion).
    TooBig,
    /// It was stopped: no file was written.
    Stopped,
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Nothing => f.write_str(tr(
                "there is nothing to export: no shapes are shown or selected",
            )),
            Self::Io(e) => f.write_str(&trf!("the file couldn't be written ({})", e)),
            Self::Merge {
                shape: Some(shape),
                why,
            } => f.write_str(&trf!(
                "{} couldn't be merged into one solid: {}",
                shape,
                why
            )),
            Self::Merge { shape: None, why } => f.write_str(&trf!(
                "the shapes couldn't be merged into one solid: {}",
                why
            )),
            Self::Stopped => f.write_str(tr("it was stopped")),
            Self::TooBig => f.write_str(tr(
                "there are more triangles than an STL file can hold (over four billion)",
            )),
        }
    }
}

impl std::error::Error for ExportError {}

/// The files `document` exports to in `format` with `options`, and what
/// they hold. `file_name` is the name of the file asked for (an OBJ names
/// its `.mtl` file after it); `generator` names the app in the file.
pub fn export_bytes(
    document: &Document,
    format: ExportFormat,
    options: &ExportOptions,
    generator: &str,
    file_name: &str,
) -> Result<ExportFiles, ExportError> {
    let options = &format.options(options);
    mesh::watch::stage(tr("getting the shapes ready"), 0.0, 0.4);
    let mut objects = prepare_for(document, options, format.frames());
    // A print is only its shapes (decision 0298): no outlines or textures.
    if format == ExportFormat::Stl {
        return write_files(&objects, format, options, generator, file_name);
    }
    // Outline shells beside their objects (decision 0201).
    let scale = options.to_file().transform_vector3(Vec3::X).length();
    let shells = outline::outline_objects(&objects, scale);
    objects.extend(shells);
    let stem = std::path::Path::new(file_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("model");
    // Painted textures (decision 0204): PNG inside a glTF.
    let texture_format = match (format, options.textures) {
        (_, TextureFormat::None) => TextureFormat::None,
        (ExportFormat::Glb, _) => TextureFormat::Png,
        (ExportFormat::Obj | ExportFormat::Stl, chosen) => chosen,
    };
    not_stopped()?;
    mesh::watch::stage(tr("making the textures"), 0.4, 0.75);
    let textures = textures::make(
        document,
        &objects,
        texture_format,
        stem,
        format == ExportFormat::Glb,
        options,
        generator,
    );
    not_stopped()?;
    let mut files = write_files_with(&objects, format, options, generator, file_name, &textures)?;
    // For Godot, a ready-made outline shader beside the file too.
    if options.godot_names
        && format == ExportFormat::Glb
        && let Some(outline) = objects.iter().find_map(|o| o.outline)
    {
        files.beside.push((
            format!("{stem}-outline.gdshader"),
            outline::godot_shader(generator, &outline).into_bytes(),
        ));
    }
    Ok(files)
}

/// Whether the export may go on: `Err` once it was stopped.
pub(crate) fn not_stopped() -> Result<(), ExportError> {
    match mesh::watch::stopped() {
        true => Err(ExportError::Stopped),
        false => Ok(()),
    }
}

/// Writes the files of an export, `all` or none ([`write_together`]).
pub(crate) fn put_down(all: &[(PathBuf, Source<'_>)]) -> Result<(), ExportError> {
    not_stopped()?;
    mesh::watch::stage(tr("writing the files"), 0.75, 1.0);
    write_together(all).map_err(|failed| match mesh::watch::stopped() {
        true => ExportError::Stopped,
        false => ExportError::Io(failed.why),
    })
}

/// The files `objects` (made with `options`) export to in `format`: the
/// one asked for, called `file_name`, and any beside it.
pub fn write_files(
    objects: &[ExportedObject],
    format: ExportFormat,
    options: &ExportOptions,
    generator: &str,
    file_name: &str,
) -> Result<ExportFiles, ExportError> {
    write_files_with(objects, format, options, generator, file_name, &[])
}

/// [`write_files`] with painted `textures` (decision 0204): inside a
/// glTF, or beside an OBJ and named in its `.mtl`.
pub fn write_files_with(
    objects: &[ExportedObject],
    format: ExportFormat,
    options: &ExportOptions,
    generator: &str,
    file_name: &str,
    textures: &[ExportTexture],
) -> Result<ExportFiles, ExportError> {
    if objects.is_empty() {
        return Err(ExportError::Nothing);
    }
    let summary = ExportSummary {
        objects: objects.len(),
        triangles: objects.iter().map(|o| o.built().triangle_count()).sum(),
        materials: file_materials(objects).len(),
    };
    let files = match format {
        ExportFormat::Stl => crate::stl::files(objects, options, generator, summary)?,
        ExportFormat::Glb => ExportFiles {
            main: crate::gltf::write_glb_textured(
                objects,
                generator,
                options.godot_names,
                textures,
                options.crisp,
            ),
            // The realism maps asked for beside it (decision 0208).
            beside: textures
                .iter()
                .filter(|t| !t.inside)
                .map(|t| (t.file_name.clone(), t.bytes.clone()))
                .collect(),
            summary,
            textures: textures.iter().map(|t| t.report.clone()).collect(),
        },
        ExportFormat::Obj => {
            let stem = std::path::Path::new(file_name)
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("materials");
            let mtl = format!("{stem}.mtl");
            // Levels of detail as objects of their own (decision 0155).
            let levels = level_objects(objects);
            let with_levels: Vec<ExportedObject>;
            let objects = if levels.is_empty() {
                objects
            } else {
                with_levels = objects
                    .iter()
                    .cloned()
                    .chain(levels.into_iter().map(|(o, _)| o))
                    .collect();
                &with_levels
            };
            let mut beside = vec![(
                mtl.clone(),
                crate::obj::write_mtl_textured(objects, generator, textures).into_bytes(),
            )];
            beside.extend(
                textures
                    .iter()
                    .map(|t| (t.file_name.clone(), t.bytes.clone())),
            );
            ExportFiles {
                main: crate::obj::write_obj(objects, options, generator, Some(&mtl)).into_bytes(),
                beside,
                summary,
                textures: textures.iter().map(|t| t.report.clone()).collect(),
            }
        }
    };
    Ok(files)
}

/// Exports `document` to the file at `path`, and any files that go
/// beside it: all of them or, when it is stopped or the disk is full, none
/// ([`write_together`]).
pub fn export_to(
    path: &std::path::Path,
    document: &Document,
    format: ExportFormat,
    options: &ExportOptions,
    generator: &str,
) -> Result<ExportSummary, ExportError> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let files = export_bytes(document, format, options, generator, name)?;
    let mut all: Vec<_> = files
        .beside
        .iter()
        .map(|(name, bytes)| (path.with_file_name(name), Source::Bytes(bytes)))
        .collect();
    all.push((path.to_path_buf(), Source::Bytes(&files.main)));
    put_down(&all)?;
    Ok(files.summary)
}

/// The materials `objects` use, each name once, in the order they are
/// first used. Two materials of the same name are one material in a file
/// (the first one's colour wins).
pub fn file_materials(objects: &[ExportedObject]) -> Vec<Material> {
    let mut out: Vec<Material> = Vec::new();
    for object in objects {
        let mut used = vec![false; object.materials.len()];
        for polygon in &object.built().polygons {
            if let Some(u) = used.get_mut(polygon.material as usize) {
                *u = true;
            }
        }
        for (material, used) in object.materials.iter().zip(used) {
            if used && !out.iter().any(|m| m.name == material.name) {
                out.push(material.clone());
            }
        }
    }
    out
}

/// `materials`' names made safe by `safe` for where they are written, no
/// two alike: "Wood 1" and "Wood_1" can both become `Wood_1`, and the
/// second would be written over the first. The one that needed no change
/// keeps its name, the others get `_2` and on, the same way each time.
/// With `endings`, no name with one of them on is another's either
/// ("Wood_Normal" beside "Wood" and its `_Normal` map).
pub(crate) fn names_apart(
    materials: &[Material],
    safe: impl Fn(&str) -> String,
    endings: &[&str],
) -> Vec<String> {
    let wanted: Vec<String> = materials.iter().map(|m| safe(&m.name)).collect();
    let mut order: Vec<usize> = (0..materials.len()).collect();
    order.sort_by_key(|i| (wanted[*i] != materials[*i].name, &materials[*i].name));
    let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut out = vec![String::new(); materials.len()];
    for i in order {
        // Windows takes "Wood" and "wood" for one file.
        let all = |name: &str| -> Vec<String> {
            let endings = endings.iter().copied().chain([""]);
            endings
                .map(|e| format!("{name}{e}").to_lowercase())
                .collect()
        };
        let mut name = wanted[i].clone();
        let mut n = 2;
        while all(&name).iter().any(|name| taken.contains(name)) {
            name = format!("{}_{n}", wanted[i]);
            n += 1;
        }
        taken.extend(all(&name));
        out[i] = name;
    }
    out
}

/// The index in [`file_materials`] of `polygon`'s material, of `object`.
pub fn file_material(files: &[Material], object: &ExportedObject, polygon: &ExportPolygon) -> u32 {
    object
        .materials
        .get(polygon.material as usize)
        .and_then(|m| files.iter().position(|f| f.name == m.name))
        .unwrap_or(0) as u32
}

/// One corner of an exported polygon: indices into its object's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExportCorner {
    /// Its point, in [`ExportMesh::points`].
    pub point: u32,
    /// Its shading normal, in [`ExportMesh::normals`].
    pub normal: u32,
    /// Its UV, in [`ExportMesh::uvs`], when the shape has UVs.
    pub uv: Option<u32>,
    /// Its UV in the second UV set, in [`ExportMesh::uvs2`], when the
    /// shape has one (decision 0241: the lightmap first).
    pub uv2: Option<u32>,
    /// Its vertex colour, in [`ExportMesh::colours`], when the shape has
    /// vertex colours (decision 0205).
    pub colour: Option<u32>,
}

/// One exported polygon (or triangle).
#[derive(Debug, Clone, PartialEq)]
pub struct ExportPolygon {
    /// Its corners, counter-clockwise seen from outside.
    pub corners: Vec<ExportCorner>,
    /// Its material slot: an index into its object's
    /// [`ExportedObject::materials`].
    pub material: u32,
}

/// An object's shape, ready to write.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportMesh {
    /// Each point once, in the file's space.
    pub points: Vec<Vec3>,
    /// Each distinct shading normal once, unit length, in the file's space.
    pub normals: Vec<Vec3>,
    /// Each distinct UV once (empty without UVs).
    pub uvs: Vec<Vec2>,
    /// Each distinct UV of the second UV set once (empty without one;
    /// decision 0241), written as glTF's `TEXCOORD_1`, Godot's UV2.
    pub uvs2: Vec<Vec2>,
    /// Each distinct vertex colour once, sRGB bytes with alpha (empty
    /// without vertex colours; decision 0205).
    pub colours: Vec<[u8; 4]>,
    /// The polygons.
    pub polygons: Vec<ExportPolygon>,
}

impl ExportMesh {
    /// How many triangles it makes in a game engine.
    pub fn triangle_count(&self) -> usize {
        self.polygons
            .iter()
            .map(|p| p.corners.len().saturating_sub(2))
            .sum()
    }
}

/// One object, ready to write.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportedObject {
    /// Its id in the scene.
    pub id: ObjectId,
    /// Its name.
    pub name: String,
    /// Where its pivot is, in the file's space.
    pub pivot: Mat4,
    /// Its shape, in the world of the file (pivot and all applied); empty
    /// when the export doesn't build it ([`Frames`]).
    pub world: ExportMesh,
    /// Its shape around its pivot, in the file's units and axes (for
    /// formats that keep each object's place apart: glTF); empty when the
    /// export doesn't build it ([`Frames`]).
    pub local: ExportMesh,
    /// Its materials, which its polygons' slots point into (never
    /// empty: the standard material when it has none of its own).
    pub materials: Vec<Material>,
    /// The collision shape a game engine makes for it (decision 0078).
    pub collision: scene::Collision,
    /// The hulls of its collision in parts (decision 0151), around its
    /// pivot in the file's units and axes as `local`: only for an object
    /// wrapped in parts, in an export with Godot's names.
    pub collision_parts: Vec<ExportMesh>,
    /// Its levels of detail (decision 0155), simplest last: only for an
    /// object with them, in an export that asks for them.
    pub levels: Vec<ExportLevel>,
    /// Its cartoon outline (decision 0201), exported as a shell beside it.
    pub outline: Option<scene::Outline>,
}

/// The objects of `document` to export with `options`, in the Objects
/// panel's order: each shown object with a shape (primitives, meshes and
/// instances), with its shape as it is now (every edit applied).
pub fn prepare(document: &Document, options: &ExportOptions) -> Vec<ExportedObject> {
    prepare_for(document, options, Frames::Both)
}

/// [`prepare`], building only the placings `frames` names.
pub fn prepare_for(
    document: &Document,
    options: &ExportOptions,
    frames: Frames,
) -> Vec<ExportedObject> {
    let scene = document.scene();
    let selection = document.selection();
    // Cutters go out as part of what they cut (decision 0135), and
    // hand-made levels as their object's levels (decision 0165).
    let cutters = scene.cutters();
    let all = scene.walk();
    let counting = mesh::watch::counting(all.len());
    all.into_iter()
        .inspect(|_| counting.step())
        .filter(|(id, _)| scene.is_shown(*id) && !cutters.contains(id))
        .filter(|(id, _)| !scene.is_level_shape(*id))
        .filter(|(id, _)| match options.what {
            ExportWhat::Everything => true,
            ExportWhat::Selected => selection
                .iter()
                .any(|s| *s == *id || scene.is_inside(*id, *s)),
        })
        // (A count for the Export window, stopped for a newer one.)
        .take_while(|_| !mesh::watch::stopped())
        .filter_map(|(id, _)| exported(scene, id, Mat4::IDENTITY, options, frames))
        .collect()
}

/// What an export of `document` with `options` would hold, worked out
/// without making the file: the Export window shows it before exporting.
/// The same numbers as [`ExportFiles::summary`] for the same export.
pub fn summary(document: &Document, options: &ExportOptions) -> ExportSummary {
    let scene = document.scene();
    let selection = document.selection();
    let mut objects = 0;
    let mut triangles = 0;
    let mut materials: Vec<String> = Vec::new();
    let cutters = scene.cutters();
    for (id, _) in scene.walk() {
        if !scene.is_shown(id) || cutters.contains(&id) || scene.is_level_shape(id) {
            continue;
        }
        if options.what == ExportWhat::Selected
            && !selection
                .iter()
                .any(|s| *s == id || scene.is_inside(id, *s))
        {
            continue;
        }
        if mesh::watch::stopped() {
            break;
        }
        let Some(shape) = scene.exported_shape(id) else {
            continue;
        };
        objects += 1;
        let list = scene.material_list(id);
        let (starts, _) = shape.face_layout();
        let mut used = vec![false; list.len()];
        for (f, pair) in starts.windows(2).enumerate() {
            let corners = (pair[1] - pair[0]) as usize;
            let face = FaceId::from_raw(f as u32);
            if corners < 3 || shape.face(face).is_none() {
                continue;
            }
            triangles += corners - 2;
            let slot = mesh::material::slot_of(&shape, face) as usize;
            // A slot with no material in the list uses the first.
            let slot = if slot < list.len() { slot } else { 0 };
            if let Some(u) = used.get_mut(slot) {
                *u = true;
            }
        }
        for (material, used) in list.iter().zip(used) {
            if used && !materials.contains(&material.name) {
                materials.push(material.name.clone());
            }
        }
        // Its outline's shell beside it (decision 0201): the same
        // triangles again, in a material of its colour.
        if let Some(outline) = scene.object(id).and_then(|o| o.outline) {
            objects += 1;
            triangles += starts
                .windows(2)
                .map(|pair| (pair[1] - pair[0]) as usize)
                .filter(|c| *c >= 3)
                .map(|c| c - 2)
                .sum::<usize>();
            let name = outline::material(&outline).name;
            if !materials.contains(&name) {
                materials.push(name);
            }
        }
    }
    ExportSummary {
        objects,
        triangles,
        materials: materials.len(),
    }
}

/// The objects of one kit piece ([decision 0078](../../../docs/decisions/0078-kit-export.md)):
/// `root` and the shown objects inside it, moved so `root`'s pivot is at
/// the file's origin (turned and sized as in the scene).
pub fn prepare_piece(
    document: &Document,
    root: ObjectId,
    options: &ExportOptions,
    frames: Frames,
) -> Vec<ExportedObject> {
    let scene = document.scene();
    let at = scene.world_matrix(root).w_axis.truncate();
    let shift = Mat4::from_translation(-at);
    let cutters = scene.cutters();
    scene
        .walk()
        .into_iter()
        .filter(|(id, _)| *id == root || scene.is_inside(*id, root))
        .filter(|(id, _)| scene.is_shown(*id) && !cutters.contains(id))
        .filter(|(id, _)| !scene.is_level_shape(*id))
        .filter_map(|(id, _)| exported(scene, id, shift, options, frames))
        .collect()
}

/// Object `id` ready to write, its place in the world moved by `shift`
/// first, with the placings `frames` names; `None` without a shape.
fn exported(
    scene: &scene::Scene,
    id: ObjectId,
    shift: Mat4,
    options: &ExportOptions,
    frames: Frames,
) -> Option<ExportedObject> {
    let to_file = options.to_file();
    let from_file = to_file.inverse();
    let object = scene.object(id)?;
    // With its live mirror's copies (decision 0088) and its modifiers
    // (decision 0142): one mesh.
    let shape = scene.exported_shape(id)?;
    let pivot = to_file * shift * scene.world_matrix(id) * from_file;
    let world = to_file * shift * scene.shape_matrix(id);
    // What a node can't hold goes into the points around its pivot.
    let (pivot, lean) = without_lean(pivot);
    let local = lean * to_file * object.offset.matrix();
    // An instance shows its original's materials.
    let materials = scene.material_list(id);
    // Shaded by the object's own smoothing (an instance's original's),
    // unless the options set one for every object.
    let own = match &object.kind {
        scene::ObjectKind::Instance(source) => *source,
        _ => id,
    };
    let hardness = options
        .hardness
        .or_else(|| scene.object(own).map(|o| o.hardness))
        .unwrap_or(Hardness::Marked);
    let shading = ExportOptions {
        hardness: Some(hardness),
        ..*options
    };
    let collision_parts = if options.godot_names {
        collision::part_hulls(scene, id, &shape, local)
    } else {
        Vec::new()
    };
    let mut levels = lods::levels(scene, id, (world, local), &shading, frames);
    let build = |on: bool, matrix: Mat4| {
        if on {
            export_mesh(&shape, matrix, &shading)
        } else {
            ExportMesh::default()
        }
    };
    let mut world = build(frames.world(), world);
    let mut local = build(frames.local(), local);
    // A slot with no material in the list uses the first.
    let meshes = levels
        .iter_mut()
        .flat_map(|l| [&mut l.world, &mut l.local])
        .chain([&mut world, &mut local]);
    for p in meshes.flat_map(|m| m.polygons.iter_mut()) {
        if p.material as usize >= materials.len() {
            p.material = 0;
        }
    }
    Some(ExportedObject {
        id,
        name: object.name.clone(),
        pivot,
        world,
        local,
        materials,
        collision: object.collision,
        collision_parts,
        levels,
        outline: object.outline,
    })
}

/// How far from square (as a cosine) a placement's axes may be from
/// rounding alone.
const SQUARE: f32 = 1e-5;

/// `pivot` as a placement a node can hold (a place, a turn and a scale),
/// and what is left to do to the points before it (decision 0323). A
/// turned object inside an unevenly scaled one leans: its axes are no
/// longer square to each other, which glTF forbids. Its node is then only
/// placed and turned (and mirrored, if it was), and its points carry the
/// lean and the size.
fn without_lean(pivot: Mat4) -> (Mat4, Mat4) {
    let axes = [pivot.x_axis, pivot.y_axis, pivot.z_axis].map(|a| a.truncate());
    let [x, y, z] = axes.map(Vec3::normalize_or_zero);
    let square = [(x, y), (x, z), (y, z)]
        .iter()
        .all(|(a, b)| a.dot(*b).abs() <= SQUARE);
    // Flat or broken placements have no way back: left as they are.
    if square || !pivot.is_finite() || pivot.determinant().abs() < 1e-24 {
        return (pivot, Mat4::IDENTITY);
    }
    let y = (y - x * y.dot(x)).normalize_or_zero();
    let z = x.cross(y) * pivot.determinant().signum();
    let node = Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), pivot.w_axis);
    (node, node.inverse() * pivot)
}

/// Bits of a number, so equal normals and UVs are listed once.
fn key3(v: Vec3) -> [u32; 3] {
    [v.x.to_bits(), v.y.to_bits(), v.z.to_bits()]
}

/// `mesh` placed by `matrix`, as polygons (or triangles) with shading
/// normals (worked out with `options.hardness`) and UVs.
pub fn export_mesh(mesh: &Mesh, matrix: Mat4, options: &ExportOptions) -> ExportMesh {
    // A mirrored placement turns polygons inside out: run them backwards.
    let flipped = matrix.determinant() < 0.0;
    let normal_matrix = matrix.inverse().transpose();
    let mut out = ExportMesh::default();
    let mut point_index: HashMap<u32, u32> = HashMap::new();
    for (v, p) in mesh.vertices() {
        point_index.insert(v.get(), out.points.len() as u32);
        out.points.push(matrix.transform_point3(p));
    }
    let (_, corner_normals) =
        mesh::corner_shading_with(mesh, options.hardness.unwrap_or(Hardness::Marked));
    let (starts, corners) = mesh.face_layout();
    let has_uv = mesh.attributes().any(|(name, domain, kind)| {
        name == mesh::attributes::UV
            && domain == mesh::Domain::Corner
            && kind == mesh::AttributeKind::Vec2
    });
    let mut normal_index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut uv_index: HashMap<[u32; 2], u32> = HashMap::new();
    // The second UV set (decision 0241), by corner.
    let second: Option<Vec<Vec2>> =
        mesh::uv_sets::second(mesh).and_then(|name| mesh::uv_sets::values(mesh, &name));
    let mut uv2_index: HashMap<[u32; 2], u32> = HashMap::new();
    // Vertex colours (decision 0205), by corner.
    let colours = mesh::colours::colours(mesh);
    let mut colour_index: HashMap<[u8; 4], u32> = HashMap::new();
    for (f, pair) in starts.windows(2).enumerate() {
        let (a, b) = (pair[0] as usize, pair[1] as usize);
        if b <= a + 2 {
            continue;
        }
        let face = FaceId::from_raw(f as u32);
        if mesh.face(face).is_none() {
            continue;
        }
        let mut all = Vec::with_capacity(b - a);
        for (k, v) in corners.iter().enumerate().take(b).skip(a) {
            let Some(point) = point_index.get(&v.get()).copied() else {
                break;
            };
            let n = normal_matrix
                .transform_vector3(corner_normals.get(k).copied().unwrap_or(Vec3::Z))
                .normalize_or(Vec3::Y);
            let next = out.normals.len() as u32;
            let normal = *normal_index.entry(key3(n)).or_insert(next);
            if normal == next {
                out.normals.push(n);
            }
            let uv = has_uv.then(|| {
                let uv = match mesh
                    .attribute(mesh::attributes::UV, AttributeElement::Corner(face, k - a))
                {
                    Some(Value::Vec2(uv)) => uv,
                    _ => Vec2::ZERO,
                };
                let next = out.uvs.len() as u32;
                let index = *uv_index
                    .entry([uv.x.to_bits(), uv.y.to_bits()])
                    .or_insert(next);
                if index == next {
                    out.uvs.push(uv);
                }
                index
            });
            let colour = colours.as_ref().map(|list| {
                let c = list.get(k).copied().unwrap_or([255; 4]);
                let next = out.colours.len() as u32;
                let index = *colour_index.entry(c).or_insert(next);
                if index == next {
                    out.colours.push(c);
                }
                index
            });
            let uv2 = second.as_ref().map(|list| {
                let uv = list.get(k).copied().unwrap_or(Vec2::ZERO);
                let next = out.uvs2.len() as u32;
                let index = *uv2_index
                    .entry([uv.x.to_bits(), uv.y.to_bits()])
                    .or_insert(next);
                if index == next {
                    out.uvs2.push(uv);
                }
                index
            });
            all.push(ExportCorner {
                point,
                normal,
                uv,
                uv2,
                colour,
            });
        }
        if all.len() != b - a {
            continue;
        }
        let material = mesh::material::slot_of(mesh, face);
        let mut push = |mut corners: Vec<ExportCorner>| {
            if flipped {
                corners.reverse();
            }
            out.polygons.push(ExportPolygon { corners, material });
        };
        if options.triangulate && all.len() > 3 {
            mesh::face_triangles(mesh, &corners[a..b], |[i, j, k]| {
                push(vec![all[i], all[j], all[k]]);
            });
        } else {
            push(all);
        }
    }
    out
}

#[cfg(test)]
mod axis_deform_tests;
mod collision;
#[cfg(test)]
mod displace_tests;
mod frames;
#[cfg(test)]
mod frames_tests;
#[cfg(test)]
mod game_bevel_tests;
pub mod graph_textures;
#[cfg(test)]
mod graph_textures_card_tests;
#[cfg(test)]
mod graph_textures_pixel_tests;
#[cfg(test)]
mod graph_textures_tests;
#[cfg(test)]
pub(crate) mod leaning_tests;
#[cfg(test)]
mod levels_tests;
mod lods;
#[cfg(test)]
mod lods_tests;
#[cfg(test)]
mod normals_tests;
mod outline;
pub mod textures;
pub use textures::{
    ChannelPacking, ExportTexture, MapsUsed, NormalStyle, TextureFormat, TextureMap, TextureReport,
    maps_going_out,
};
#[cfg(test)]
mod outline_tests;
#[cfg(test)]
mod realism_export_tests;
#[cfg(test)]
mod struts_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod texture_tests;
#[cfg(test)]
mod triangulate_tests;
#[cfg(test)]
pub(crate) mod vertex_colour_tests;
