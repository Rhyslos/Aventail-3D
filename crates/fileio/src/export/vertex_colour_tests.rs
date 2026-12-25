//! Vertex colours look the same in an engine as in the app (decision
//! 0323): glTF multiplies them with the material's colour and texture,
//! while the app lays them over the colour. The December 2026 review found
//! green over red coming out black (its C5).

use super::*;
use scene::{Command, ObjectKind, Operation, PrimitiveKind};
use serde_json::Value as Json;

fn cube(doc: &mut Document, material: &str, colour: [f32; 3]) -> ObjectId {
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    doc.execute(Command::SetMaterials {
        id,
        materials: vec![Material {
            name: material.into(),
            color: colour,
        }],
    })
    .unwrap();
    id
}

/// A red cube, and a cube of the same material coloured green: for
/// Godot's check.
pub(crate) fn red_and_green() -> Document {
    let mut doc = Document::new();
    let green = cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    colour_all(&mut doc, green, [0, 255, 0, 255]);
    cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    doc
}

/// Gives every corner of `id` the colour `colour`.
fn colour_all(doc: &mut Document, id: ObjectId, colour: [u8; 4]) {
    let mesh = doc.scene().evaluated(id).unwrap().mesh.clone();
    let corners = mesh
        .faces()
        .flat_map(|(f, list)| list.iter().map(move |v| (f, *v, colour)))
        .collect();
    doc.execute(Command::Record {
        id,
        operation: Operation::PaintColours {
            corners,
            anchors: None,
        },
    })
    .unwrap();
}

fn painted(doc: &mut Document, material: &str) {
    let mut set = paint::TextureSet::new(64).unwrap();
    set.layers
        .push(paint::Layer::fill("Blue", [0, 0, 255, 255]));
    doc.execute(Command::SetTextureSet {
        material: material.into(),
        set: Some(set),
    })
    .unwrap();
}

/// The file's JSON, and what each object's first corner shows without
/// light: its material's colour times its vertex colour, as glTF says
/// (linear), or `None` with a texture.
fn shown(doc: &Document, options: &ExportOptions) -> (Json, Vec<Option<Vec3>>) {
    let files = export_bytes(doc, ExportFormat::Glb, options, "App", "a.glb").unwrap();
    let (json, bin) = crate::gltf::tests::parts(&files.main);
    let shown = json["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mesh| {
            let primitive = &mesh["primitives"][0];
            let material = primitive["material"].as_u64().unwrap() as usize;
            let pbr = &json["materials"][material]["pbrMetallicRoughness"];
            let own = primitive["attributes"].get("COLOR_0").map(|a| {
                crate::gltf::tests::floats(&json, &bin, a.as_u64().unwrap() as usize)[..3].to_vec()
            });
            if pbr.get("baseColorTexture").is_some() {
                assert!(own.is_none(), "a texture is never tinted");
                return None;
            }
            let base = |c: usize| pbr["baseColorFactor"][c].as_f64().unwrap() as f32;
            let base = Vec3::new(base(0), base(1), base(2));
            Some(own.map_or(base, |c| base * Vec3::from_slice(&c)))
        })
        .collect();
    (json, shown)
}

fn near(a: Option<Vec3>, b: Vec3) {
    assert!(a.is_some_and(|a| a.abs_diff_eq(b, 5e-3)), "{a:?}, not {b}");
}

fn options() -> ExportOptions {
    ExportOptions::default()
}

#[test]
fn green_over_red_or_grey_is_green() {
    for under in [[1.0, 0.0, 0.0], [0.8; 3], [0.0; 3]] {
        let mut doc = Document::new();
        let id = cube(&mut doc, "Red", under);
        colour_all(&mut doc, id, [0, 255, 0, 255]);
        let (json, shown) = shown(&doc, &options());
        near(shown[0], Vec3::Y);
        // The only material keeps its name.
        assert_eq!(json["materials"].as_array().unwrap().len(), 1);
        assert_eq!(json["materials"][0]["name"], "Red");
    }
}

#[test]
fn a_see_through_colour_is_laid_over_the_materials() {
    let mut doc = Document::new();
    let id = cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    colour_all(&mut doc, id, [0, 255, 0, 51]);
    let (json, shown) = shown(&doc, &options());
    // A fifth green, as the viewport mixes them.
    near(shown[0], Vec3::new(0.8, 0.2, 0.0));
    let files = export_bytes(&doc, ExportFormat::Glb, &options(), "App", "a.glb").unwrap();
    let (_, bin) = crate::gltf::tests::parts(&files.main);
    let list = json["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"]
        .as_u64()
        .unwrap() as usize;
    // Its alpha is there for a shader of the game's own.
    let alpha = crate::gltf::tests::floats(&json, &bin, list)[3];
    assert!((alpha - 0.2).abs() < 1e-4, "{alpha}");
}

#[test]
fn two_materials_each_show_through_with_their_own_colour() {
    let mut doc = Document::new();
    let id = cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    let blue = Material {
        name: "Blue".into(),
        color: [0.0, 0.0, 1.0],
    };
    let red = doc.scene().material_list(id)[0].clone();
    doc.execute(Command::SetMaterials {
        id,
        materials: vec![red, blue],
    })
    .unwrap();
    let top = doc
        .scene()
        .evaluated(id)
        .unwrap()
        .mesh
        .faces()
        .next()
        .unwrap()
        .0;
    doc.execute(Command::Record {
        id,
        operation: Operation::SetMaterial {
            faces: vec![top],
            slot: 1,
            anchors: None,
        },
    })
    .unwrap();
    colour_all(&mut doc, id, [0, 255, 0, 0]);
    let files = export_bytes(&doc, ExportFormat::Glb, &options(), "App", "a.glb").unwrap();
    let (json, bin) = crate::gltf::tests::parts(&files.main);
    for primitive in json["meshes"][0]["primitives"].as_array().unwrap() {
        let material = primitive["material"].as_u64().unwrap() as usize;
        let list = primitive["attributes"]["COLOR_0"].as_u64().unwrap() as usize;
        let colours = crate::gltf::tests::floats(&json, &bin, list);
        let expected = match json["materials"][material]["name"].as_str().unwrap() {
            "Red" => Vec3::X,
            _ => Vec3::Z,
        };
        let index = primitive["indices"].as_u64().unwrap() as usize;
        let view =
            &json["bufferViews"][json["accessors"][index]["bufferView"].as_u64().unwrap() as usize];
        let at = view["byteOffset"].as_u64().unwrap() as usize;
        let first = u32::from_le_bytes(bin[at..at + 4].try_into().unwrap()) as usize;
        near(Some(Vec3::from_slice(&colours[first * 4..])), expected);
    }
}

#[test]
fn a_material_shared_with_a_plain_shape_keeps_its_colour_there() {
    let mut doc = Document::new();
    let green = cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    colour_all(&mut doc, green, [0, 255, 0, 255]);
    cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    // A material of the very name the white one would get.
    cube(&mut doc, "Red-vertex-colours", [0.0, 0.0, 1.0]);
    let (json, shown) = shown(&doc, &options());
    // The newest first, as in the Objects panel.
    near(shown[0], Vec3::Z);
    near(shown[1], Vec3::X);
    near(shown[2], Vec3::Y);
    let mut names: Vec<&str> = json["materials"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 3, "{names:?}");
    assert!(names.contains(&"Red"));
}

#[test]
fn a_painted_texture_goes_out_as_painted() {
    let mut doc = Document::new();
    let id = cube(&mut doc, "Red", [1.0, 0.0, 0.0]);
    // As after "From the texture": the picture's own colours again.
    colour_all(&mut doc, id, [0, 0, 255, 255]);
    painted(&mut doc, "Red");
    let (json, textured) = shown(&doc, &options());
    assert_eq!(textured, [None]);
    let pbr = &json["materials"][0]["pbrMetallicRoughness"];
    assert_eq!(
        pbr["baseColorFactor"],
        serde_json::json!([1.0, 1.0, 1.0, 1.0])
    );
    // With the textures left out, the vertex colours are the colour.
    let without = ExportOptions {
        textures: TextureFormat::None,
        ..options()
    };
    near(shown(&doc, &without).1[0], Vec3::Z);
}
