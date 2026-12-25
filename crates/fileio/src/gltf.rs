//! glTF files: writing exported objects as binary glTF (`.glb`)
//! ([decision 0072](../../../docs/decisions/0072-gltf-export.md)).
//!
//! glTF is the open format Godot and Substance Painter read best. A
//! `.glb` is one file in three parts: a 12-byte header, a JSON part
//! describing the scene (nodes, meshes, materials, and *accessors* that
//! say where each list of numbers sits), and a binary part holding the
//! numbers themselves.
//!
//! Each object becomes a **node** placed at its pivot (so Godot places,
//! turns and snaps it by the pivot set in the app), holding a **mesh**
//! of its shape around that pivot. glTF is always metres with Y up, and
//! always triangles: the export is made that way whatever the window
//! says. A glTF vertex is one point with one normal, one UV and (with
//! UVs) one MikkTSpace tangent, so points are split where those break,
//! as every engine does.

use crate::export::{ExportCorner, ExportMesh, ExportedObject, TextureMap};
use glam::{Vec2, Vec3, Vec4};
use serde_json::{Value as Json, json};
use std::collections::HashMap;

/// glTF's number for a list of vertex values.
const ARRAY_BUFFER: u32 = 34962;
/// glTF's number for a list of triangle corners.
const ELEMENT_ARRAY_BUFFER: u32 = 34963;
/// glTF's number for 32-bit floating point values.
const FLOAT: u32 = 5126;
/// glTF's number for unsigned 32-bit whole numbers.
const UNSIGNED_INT: u32 = 5125;
/// glTF's number for drawing triangles.
const TRIANGLES: u32 = 4;

/// The binary part being built, and the JSON lists that describe it.
#[derive(Default)]
struct Builder {
    bin: Vec<u8>,
    views: Vec<Json>,
    accessors: Vec<Json>,
}

impl Builder {
    /// Adds `bytes` as a buffer view (aligned to 4 bytes), and returns its
    /// index.
    fn view(&mut self, bytes: &[u8], target: u32) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
            "target": target,
        }));
        self.views.len() - 1
    }

    /// Adds an image's bytes as a buffer view (aligned to 4 bytes, with no
    /// target, as glTF wants for images), and returns its index.
    fn image_view(&mut self, bytes: &[u8]) -> usize {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": offset,
            "byteLength": bytes.len(),
        }));
        self.views.len() - 1
    }

    /// Adds a list of 3-number vectors, with its bounds when `bounds`
    /// (glTF requires them for positions), and returns its accessor.
    fn vec3s(&mut self, values: &[Vec3], bounds: bool) -> usize {
        let bytes: Vec<u8> = values
            .iter()
            .flat_map(|v| v.to_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        let view = self.view(&bytes, ARRAY_BUFFER);
        let mut accessor = json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": values.len(),
            "type": "VEC3",
        });
        if bounds {
            let min = values
                .iter()
                .copied()
                .fold(Vec3::splat(f32::MAX), Vec3::min);
            let max = values
                .iter()
                .copied()
                .fold(Vec3::splat(f32::MIN), Vec3::max);
            accessor["min"] = json!(min.to_array());
            accessor["max"] = json!(max.to_array());
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    /// Adds a list of 2-number vectors, and returns its accessor.
    fn vec2s(&mut self, values: &[Vec2]) -> usize {
        let bytes: Vec<u8> = values
            .iter()
            .flat_map(|v| v.to_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        let view = self.view(&bytes, ARRAY_BUFFER);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": values.len(),
            "type": "VEC2",
        }));
        self.accessors.len() - 1
    }

    /// Adds a list of 4-number vectors, and returns its accessor.
    fn vec4s(&mut self, values: &[Vec4]) -> usize {
        let bytes: Vec<u8> = values
            .iter()
            .flat_map(|v| v.to_array())
            .flat_map(f32::to_le_bytes)
            .collect();
        let view = self.view(&bytes, ARRAY_BUFFER);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": FLOAT,
            "count": values.len(),
            "type": "VEC4",
        }));
        self.accessors.len() - 1
    }

    /// Adds triangle corners, and returns their accessor.
    fn indices(&mut self, values: &[u32]) -> usize {
        let bytes: Vec<u8> = values.iter().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&bytes, ELEMENT_ARRAY_BUFFER);
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": UNSIGNED_INT,
            "count": values.len(),
            "type": "SCALAR",
        }));
        self.accessors.len() - 1
    }
}

/// A glTF vertex list: one vertex for each distinct point, normal, UV
/// and tangent a shape's corners use, and the triangles over them, by
/// material slot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Vertices {
    /// Where each vertex is.
    pub positions: Vec<Vec3>,
    /// Its normal.
    pub normals: Vec<Vec3>,
    /// Its UV (glTF's way up: V counts down from the top), when the shape
    /// has UVs.
    pub uvs: Option<Vec<Vec2>>,
    /// Its UV in the second set (glTF's `TEXCOORD_1`, decision 0241), when
    /// the shape has one.
    pub uvs2: Option<Vec<Vec2>>,
    /// Its MikkTSpace tangent and handedness (decision 0073), when the
    /// shape has UVs: what a normal map baked in Substance Painter needs
    /// to look the same in the engine.
    pub tangents: Option<Vec<Vec4>>,
    /// Its vertex colour, linear with alpha, when the shape has vertex
    /// colours (decision 0205), before it is laid over its material's
    /// colour ([`laid_over`]).
    pub colours: Option<Vec<Vec4>>,
    /// Triangle corners for each material slot, in slot order.
    pub triangles: Vec<(u32, Vec<u32>)>,
}

/// A shape's triangles, for MikkTSpace to read and write back.
struct Mikk<'a> {
    shape: &'a ExportMesh,
    triangles: &'a [(u32, [ExportCorner; 3])],
    tangents: Vec<[Vec4; 3]>,
}

impl Mikk<'_> {
    fn corner(&self, face: usize, vert: usize) -> ExportCorner {
        self.triangles[face].1[vert]
    }
}

impl bevy_mikktspace::Geometry for Mikk<'_> {
    fn num_faces(&self) -> usize {
        self.triangles.len()
    }

    fn num_vertices_of_face(&self, _face: usize) -> usize {
        3
    }

    fn position(&self, face: usize, vert: usize) -> [f32; 3] {
        self.shape.points[self.corner(face, vert).point as usize].to_array()
    }

    fn normal(&self, face: usize, vert: usize) -> [f32; 3] {
        self.shape.normals[self.corner(face, vert).normal as usize].to_array()
    }

    fn tex_coord(&self, face: usize, vert: usize) -> [f32; 2] {
        // V up, unlike the UVs the file holds: see `vertices`.
        uv(self.shape, self.corner(face, vert)).to_array()
    }

    fn set_tangent(
        &mut self,
        tangent: Option<bevy_mikktspace::TangentSpace>,
        face: usize,
        vert: usize,
    ) {
        let t = Vec4::from_array(tangent.unwrap_or_default().tangent_encoded());
        self.tangents[face][vert] = if t.truncate().is_finite() && t.truncate().length() > 0.5 {
            t
        } else {
            // A corner whose triangles have no UV area anywhere (a thin
            // bevel's corner can have UVs all on one spot) gets no
            // tangent from MikkTSpace. glTF needs a unit one: any
            // direction square to its normal will do, as nothing is
            // painted there (decision 0156).
            let normal = Vec3::from_array(self.normal(face, vert));
            let side = if normal.is_finite() && normal.length() > 0.5 {
                normal.normalize().any_orthonormal_vector()
            } else {
                Vec3::X
            };
            side.extend(1.0)
        };
    }
}

/// A corner's UV, V up.
fn uv(shape: &ExportMesh, corner: ExportCorner) -> Vec2 {
    corner.uv.map_or(Vec2::ZERO, |t| shape.uvs[t as usize])
}

/// A corner's UV the way glTF holds it: V counting down from the top.
fn gltf_uv(shape: &ExportMesh, corner: ExportCorner) -> Vec2 {
    let uv = uv(shape, corner);
    Vec2::new(uv.x, 1.0 - uv.y)
}

/// The glTF vertices and triangles of `shape` (its polygons must be
/// triangles; others are cut as a fan). With UVs, every corner gets its
/// MikkTSpace tangent.
///
/// The tangents are worked out with V up, though the file's V counts down.
/// A normal map's green is up the picture (glTF says so), and a reader
/// finds "up" on the surface as `cross(normal, tangent) * w`. Worked out
/// on the file's own V, that way points *down* the picture, and every bump
/// is lit upside down (decision 0322: it was so until the December 2026
/// review). It is also how the baker's tangents are made
/// (`bake::maps::tangents`), so its maps are read as they were baked.
pub fn vertices(shape: &ExportMesh) -> Vertices {
    let triangles: Vec<(u32, [ExportCorner; 3])> = shape
        .polygons
        .iter()
        .flat_map(|p| {
            let c = &p.corners;
            (1..c.len().saturating_sub(1)).map(move |i| (p.material, [c[0], c[i], c[i + 1]]))
        })
        .collect();
    let has_uvs = !shape.uvs.is_empty();
    let tangents = if has_uvs {
        let mut mikk = Mikk {
            shape,
            triangles: &triangles,
            tangents: vec![[Vec4::new(1.0, 0.0, 0.0, 1.0); 3]; triangles.len()],
        };
        // Never fails: its error type has no values.
        let _ = bevy_mikktspace::generate_tangents(&mut mikk);
        Some(mikk.tangents)
    } else {
        None
    };
    let mut out = Vertices {
        uvs: has_uvs.then(Vec::new),
        uvs2: (!shape.uvs2.is_empty()).then(Vec::new),
        tangents: has_uvs.then(Vec::new),
        colours: (!shape.colours.is_empty()).then(Vec::new),
        ..Vertices::default()
    };
    type Key = (
        u32,
        u32,
        Option<u32>,
        Option<[u32; 4]>,
        Option<u32>,
        Option<u32>,
    );
    let mut index: HashMap<Key, u32> = HashMap::new();
    let mut by_slot: std::collections::BTreeMap<u32, Vec<u32>> = std::collections::BTreeMap::new();
    for (t, (material, corners)) in triangles.iter().enumerate() {
        let list = by_slot.entry(*material).or_default();
        for (k, c) in corners.iter().enumerate() {
            let tangent = tangents.as_ref().map(|all| all[t][k]);
            let key = (
                c.point,
                c.normal,
                c.uv,
                tangent.map(|v| v.to_array().map(f32::to_bits)),
                c.colour,
                c.uv2,
            );
            let next = out.positions.len() as u32;
            let id = *index.entry(key).or_insert(next);
            if id == next {
                out.positions.push(shape.points[c.point as usize]);
                out.normals.push(shape.normals[c.normal as usize]);
                if let Some(uvs) = &mut out.uvs {
                    uvs.push(gltf_uv(shape, *c));
                }
                if let Some(uvs) = &mut out.uvs2 {
                    let uv = c.uv2.map_or(Vec2::ZERO, |t| shape.uvs2[t as usize]);
                    uvs.push(Vec2::new(uv.x, 1.0 - uv.y));
                }
                if let (Some(list), Some(tangent)) = (&mut out.tangents, tangent) {
                    list.push(tangent);
                }
                if let Some(list) = &mut out.colours {
                    let c = c
                        .colour
                        .and_then(|i| shape.colours.get(i as usize).copied())
                        .unwrap_or([255; 4]);
                    list.push(Vec4::new(
                        linear(f32::from(c[0]) / 255.0),
                        linear(f32::from(c[1]) / 255.0),
                        linear(f32::from(c[2]) / 255.0),
                        f32::from(c[3]) / 255.0,
                    ));
                }
            }
            list.push(id);
        }
    }
    out.triangles = by_slot.into_iter().collect();
    out
}

/// Vertex `colours` laid over a material's `colour` (sRGB) by their alpha,
/// as the viewport shows them. The alpha stays beside them for a game's
/// own shaders; a solid material's is never looked at.
fn laid_over(colours: &[Vec4], colour: [f32; 3]) -> Vec<Vec4> {
    let under = Vec3::from(colour.map(linear));
    colours
        .iter()
        .map(|c| under.lerp(c.truncate(), c.w).extend(c.w))
        .collect()
}

/// The materials of a glTF file as its shapes use them (decision 0323):
/// each of the file's materials as it is, and again in white for shapes
/// whose vertex colours are its colour, since glTF multiplies the two.
#[derive(Default)]
struct UsedMaterials {
    /// Which of the file's materials each is, and whether it is the white
    /// one for vertex colours, in the order first used.
    list: Vec<(usize, bool)>,
}

impl UsedMaterials {
    /// The number in the glTF file of the file's material `index`.
    fn number(&mut self, index: usize, coloured: bool) -> usize {
        let wanted = (index, coloured);
        self.list
            .iter()
            .position(|m| *m == wanted)
            .unwrap_or_else(|| {
                self.list.push(wanted);
                self.list.len() - 1
            })
    }

    /// Material `at`'s name in the file: its own, or with an ending when
    /// other shapes use the same one in its own colour.
    fn name(&self, at: usize, materials: &[scene::Material]) -> String {
        let (index, coloured) = self.list[at];
        let name = materials.get(index).map_or("", |m| m.name.as_str());
        if !coloured || !self.list.contains(&(index, false)) {
            return name.to_string();
        }
        let taken = |n: &str| materials.iter().any(|m| m.name == n);
        let mut own = format!("{name}-vertex-colours");
        while taken(&own) {
            own.push('_');
        }
        own
    }
}

/// The column-major 4 × 4 matrix of a node, as glTF lists it, with the
/// crumbs of turning (a 0 worked out as 0.00000004) swept to 0.
fn matrix(m: glam::Mat4) -> [f32; 16] {
    m.to_cols_array()
        .map(|x| if x.abs() < 1e-6 { 0.0 } else { x })
}

/// The name an object's node gets: with `godot_names`, its collision as
/// Godot reads it from the name (decision 0078): `-col` for the shape
/// itself, `-convcol` for it wrapped.
fn node_name(object: &ExportedObject, godot_names: bool) -> String {
    match (godot_names, object.collision) {
        (true, scene::Collision::Mesh) => format!("{}-col", object.name),
        (true, scene::Collision::Convex) => format!("{}-convcol", object.name),
        _ => object.name.clone(),
    }
}

/// A box around `shape`'s points, as a shape of six sides facing out.
fn box_around(shape: &crate::export::ExportMesh) -> crate::export::ExportMesh {
    use crate::export::{ExportCorner, ExportMesh, ExportPolygon};
    let (min, max) = shape.points.iter().fold(
        (glam::Vec3::splat(f32::MAX), glam::Vec3::splat(f32::MIN)),
        |(lo, hi), p| (lo.min(*p), hi.max(*p)),
    );
    let corner = |i: usize| {
        glam::Vec3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    // Each side: its corners counter-clockwise seen from outside, and the
    // way it faces.
    let sides: [([u32; 4], glam::Vec3); 6] = [
        ([0, 2, 6, 4], -glam::Vec3::X),
        ([1, 5, 7, 3], glam::Vec3::X),
        ([0, 4, 5, 1], -glam::Vec3::Y),
        ([2, 3, 7, 6], glam::Vec3::Y),
        ([0, 1, 3, 2], -glam::Vec3::Z),
        ([4, 6, 7, 5], glam::Vec3::Z),
    ];
    ExportMesh {
        colours: Vec::new(),
        points: (0..8).map(corner).collect(),
        normals: sides.iter().map(|(_, n)| *n).collect(),
        uvs: Vec::new(),
        uvs2: Vec::new(),
        polygons: sides
            .iter()
            .enumerate()
            .map(|(n, (c, _))| ExportPolygon {
                corners: c
                    .iter()
                    .map(|p| ExportCorner {
                        colour: None,
                        point: *p,
                        normal: n as u32,
                        uv: None,
                        uv2: None,
                    })
                    .collect(),
                material: 0,
            })
            .collect(),
    }
}

/// The glTF extension for a glow brighter than its colour.
const EMISSIVE_STRENGTH_EXTENSION: &str = "KHR_materials_emissive_strength";

/// The glTF extension that hides a node (`KHR_node_visibility`), which
/// Godot reads (decision 0155).
const NODE_VISIBILITY_EXTENSION: &str = "KHR_node_visibility";

/// The bytes of a binary glTF file holding `objects` (made with metres,
/// Y up and triangles), naming `generator` as the program that made it.
/// With `godot_names`, objects' names carry their collision for Godot,
/// an object that collides as a box gets a box beside it called
/// `name-convcolonly` (decision 0078), and one wrapped in parts gets its
/// parts beside it, `name-part1-convcolonly` and on (decision 0151).
/// Levels of detail go beside their object as `name_LOD1` and on, with
/// their distances in `extras` (hidden for Godot; decision 0155).
pub fn write_glb(objects: &[ExportedObject], generator: &str, godot_names: bool) -> Vec<u8> {
    write_glb_textured(objects, generator, godot_names, &[], false)
}

/// The glTF sampler's filters for textures read smooth, or `crisp` (pixel
/// art, decision 0287): magnified texels stay sharp squares (`NEAREST`)
/// and far away the nearest texel of the blended smaller copies is read
/// (`NEAREST_MIPMAP_LINEAR`). Godot turns that into its
/// `TEXTURE_FILTER_NEAREST_WITH_MIPMAPS` and Unity's glTFast into the
/// Point filter (both checked in their source code).
pub fn sampler_filters(crisp: bool) -> (u32, u32) {
    if crisp { (9728, 9986) } else { (9729, 9987) }
}

/// [`write_glb`] with painted `textures` (PNG, decision 0204) inside it,
/// each its material's base colour texture, read crisp for pixel art
/// when `crisp` ([`sampler_filters`]).
pub fn write_glb_textured(
    objects: &[ExportedObject],
    generator: &str,
    godot_names: bool,
    textures: &[crate::export::ExportTexture],
    crisp: bool,
) -> Vec<u8> {
    let materials = crate::export::file_materials(objects);
    // Which of them have a painted colour, which vertex colours give way
    // to, as in the Painted view (decision 0323).
    let painted: Vec<bool> = materials
        .iter()
        .map(|m| {
            textures
                .iter()
                .any(|t| t.material == m.name && t.map == TextureMap::Colour && t.inside)
        })
        .collect();
    let mut used_materials = UsedMaterials::default();
    let boxes: Vec<ExportedObject> = if godot_names {
        objects
            .iter()
            .filter(|o| o.collision == scene::Collision::Box && !o.local.points.is_empty())
            .map(|o| {
                let shape = box_around(&o.local);
                ExportedObject {
                    name: format!("{}-convcolonly", o.name),
                    world: shape.clone(),
                    local: shape,
                    collision: scene::Collision::None,
                    collision_parts: Vec::new(),
                    levels: Vec::new(),
                    outline: None,
                    ..o.clone()
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    // Collision in parts: each part beside its object (decision 0151).
    let parts = crate::export::part_objects(objects);
    // Levels of detail: each beside its object (decision 0155).
    let levels = crate::export::level_objects(objects);
    let mut b = Builder::default();
    let mut nodes = Vec::new();
    let mut meshes = Vec::new();
    let mut hidden_nodes = false;
    let marked = objects
        .iter()
        .map(|o| (o, crate::export::level_marks(o).first().copied()))
        .map(|(o, mark)| (o, mark.filter(|_| !o.levels.is_empty())));
    let plain = boxes.iter().chain(&parts).map(|o| (o, None));
    let levels = levels.iter().map(|(o, mark)| (o, Some(*mark)));
    for (object, mark) in marked.chain(plain).chain(levels) {
        let vertices = vertices(&object.local);
        if vertices.positions.is_empty() {
            continue;
        }
        let position = b.vec3s(&vertices.positions, true);
        let normal = b.vec3s(&vertices.normals, false);
        let uv = vertices.uvs.as_ref().map(|uvs| b.vec2s(uvs));
        let uv2 = vertices.uvs2.as_ref().map(|uvs| b.vec2s(uvs));
        let tangent = vertices.tangents.as_ref().map(|t| b.vec4s(t));
        // One list of colours for each material colour they lie over; one
        // for all when nothing shows through them.
        let solid = vertices
            .colours
            .as_ref()
            .is_some_and(|c| c.iter().all(|c| c.w >= 1.0));
        let mut colour_lists: Vec<(Option<usize>, usize)> = Vec::new();
        let primitives: Vec<Json> = vertices
            .triangles
            .iter()
            .filter(|(_, corners)| !corners.is_empty())
            .map(|(slot, corners)| {
                let material = object
                    .materials
                    .get(*slot as usize)
                    .and_then(|m| materials.iter().position(|f| f.name == m.name))
                    .unwrap_or(0);
                let indices = b.indices(corners);
                let shown = vertices
                    .colours
                    .as_ref()
                    .filter(|_| !painted.get(material).copied().unwrap_or(false));
                let colour = shown.map(|colours| {
                    let over = (!solid).then_some(material);
                    let made = colour_lists.iter().find(|(o, _)| *o == over);
                    made.map(|(_, list)| *list).unwrap_or_else(|| {
                        let under = materials.get(material).map_or([0.8; 3], |m| m.color);
                        let list = b.vec4s(&laid_over(colours, under));
                        colour_lists.push((over, list));
                        list
                    })
                });
                let material = used_materials.number(material, colour.is_some());
                let mut attributes = json!({ "POSITION": position, "NORMAL": normal });
                if let Some(uv) = uv {
                    attributes["TEXCOORD_0"] = json!(uv);
                }
                if let Some(uv2) = uv2 {
                    attributes["TEXCOORD_1"] = json!(uv2);
                }
                if let Some(tangent) = tangent {
                    attributes["TANGENT"] = json!(tangent);
                }
                if let Some(colour) = colour {
                    attributes["COLOR_0"] = json!(colour);
                }
                json!({
                    "attributes": attributes,
                    "indices": indices,
                    "material": material,
                    "mode": TRIANGLES,
                })
            })
            .collect();
        let name = node_name(object, godot_names);
        meshes.push(json!({ "name": name, "primitives": primitives }));
        let mut node = json!({ "name": name, "mesh": meshes.len() - 1 });
        if !object.pivot.abs_diff_eq(glam::Mat4::IDENTITY, 1e-6) {
            node["matrix"] = json!(matrix(object.pivot));
        }
        if let Some(mark) = mark {
            node["extras"] = json!({
                "lod_level": mark.level,
                "lod_begin": mark.begin,
                "lod_end": mark.end,
            });
            // Godot shows every node it imports: the levels wait hidden
            // until they are set up (Godot reads `KHR_node_visibility`).
            if godot_names && mark.level > 0 {
                let mut extensions = serde_json::Map::new();
                extensions.insert(
                    NODE_VISIBILITY_EXTENSION.to_string(),
                    json!({ "visible": false }),
                );
                node["extensions"] = Json::Object(extensions);
                hidden_nodes = true;
            }
        }
        nodes.push(node);
    }
    // Painted textures (decision 0204): each image in the binary part,
    // the material's base colour texture, its colour white.
    if used_materials.list.is_empty() {
        used_materials.number(0, false);
    }
    let mut gltf_materials = gltf_materials(&used_materials, &materials);
    let mut images = Vec::new();
    let mut gltf_textures = Vec::new();
    let mut bright_glow = false;
    if let Json::Array(list) = &mut gltf_materials {
        for ((index, _), json) in used_materials.list.iter().zip(list.iter_mut()) {
            let Some(m) = materials.get(*index) else {
                continue;
            };
            let mut add = |map: TextureMap| -> Option<usize> {
                let t = textures
                    .iter()
                    .find(|t| t.material == m.name && t.map == map && t.inside)?;
                let view = b.image_view(&t.bytes);
                images.push(
                    json!({ "name": t.file_name, "mimeType": "image/png", "bufferView": view }),
                );
                gltf_textures.push(json!({ "source": images.len() - 1, "sampler": 0 }));
                Some(gltf_textures.len() - 1)
            };
            if let Some(index) = add(TextureMap::Colour) {
                json["pbrMetallicRoughness"]["baseColorFactor"] = json!([1.0, 1.0, 1.0, 1.0]);
                json["pbrMetallicRoughness"]["baseColorTexture"] = json!({ "index": index });
            }
            // The realism channels (decision 0208): roughness and metal
            // from the ORM's green and blue, as glTF lays them out.
            if let Some(index) = add(TextureMap::Orm) {
                json["pbrMetallicRoughness"]["metallicFactor"] = json!(1.0);
                json["pbrMetallicRoughness"]["roughnessFactor"] = json!(1.0);
                json["pbrMetallicRoughness"]["metallicRoughnessTexture"] =
                    json!({ "index": index });
            }
            // The height's bumps (decision 0211), green up as glTF says.
            if let Some(index) = add(TextureMap::Normal) {
                json["normalTexture"] = json!({ "index": index });
            }
            if let Some(index) = add(TextureMap::Emissive) {
                json["emissiveFactor"] = json!([1.0, 1.0, 1.0]);
                json["emissiveTexture"] = json!({ "index": index });
                // A glow brighter than its colour: glTF's emissive
                // strength, which Godot, Unity's glTFast and Unreal read.
                let strength = textures
                    .iter()
                    .find(|t| t.material == m.name && t.map == TextureMap::Emissive)
                    .map_or(1.0, |t| t.glow_strength);
                if strength > 1.0 {
                    let mut extensions = serde_json::Map::new();
                    extensions.insert(
                        EMISSIVE_STRENGTH_EXTENSION.to_string(),
                        json!({ "emissiveStrength": strength }),
                    );
                    json["extensions"] = Json::Object(extensions);
                    bright_glow = true;
                }
            }
        }
    }
    let mut document = json!({
        "asset": { "version": "2.0", "generator": generator },
        "scene": 0,
        "scenes": [{ "nodes": (0..nodes.len()).collect::<Vec<_>>() }],
        "nodes": nodes,
        "meshes": meshes,
        "materials": gltf_materials,
        "buffers": [{ "byteLength": b.bin.len() }],
    });
    if !images.is_empty() {
        document["images"] = json!(images);
        document["textures"] = json!(gltf_textures);
        // Smooth, with smaller copies, repeating: as the viewport shows it
        // (crisp for pixel art).
        let (mag, min) = sampler_filters(crisp);
        document["samplers"] = json!([{
            "magFilter": mag,
            "minFilter": min,
            "wrapS": 10497,
            "wrapT": 10497,
        }]);
    }
    let mut used = Vec::new();
    if hidden_nodes {
        used.push(NODE_VISIBILITY_EXTENSION);
    }
    if bright_glow {
        used.push(EMISSIVE_STRENGTH_EXTENSION);
    }
    if !used.is_empty() {
        document["extensionsUsed"] = json!(used);
    }
    if !b.views.is_empty() {
        document["bufferViews"] = json!(b.views);
        document["accessors"] = json!(b.accessors);
    }
    glb(&document, b.bin)
}

/// The `used` materials: each one's name and colour (a plain, matte,
/// non-metal surface), white where vertex colours are the colour. glTF
/// colours are linear, so the colour picked (sRGB, as seen on screen) is
/// converted. Without any, the standard one.
fn gltf_materials(used: &UsedMaterials, materials: &[scene::Material]) -> Json {
    let standard = [scene::Material::standard()];
    let materials = if materials.is_empty() {
        &standard[..]
    } else {
        materials
    };
    Json::Array(
        used.list
            .iter()
            .enumerate()
            .map(|(at, (index, coloured))| {
                let colour = materials.get(*index).map_or([0.8; 3], |m| m.color);
                let [r, g, b] = if *coloured {
                    [1.0; 3]
                } else {
                    colour.map(linear)
                };
                json!({
                    "name": used.name(at, materials),
                    "pbrMetallicRoughness": {
                        "baseColorFactor": [r, g, b, 1.0],
                        "metallicFactor": 0.0,
                        "roughnessFactor": 0.8,
                    },
                })
            })
            .collect(),
    )
}

/// An sRGB colour channel (0 to 1) as linear light.
fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The binary container: header, JSON part (padded with spaces) and
/// binary part (padded with zeros).
fn glb(document: &Json, mut bin: Vec<u8>) -> Vec<u8> {
    let mut text = document.to_string().into_bytes();
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

#[cfg(test)]
mod tangent_tests;
#[cfg(test)]
pub(crate) mod tests;
