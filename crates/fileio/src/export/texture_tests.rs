//! Painted textures in exports (decision 0204): inside a glTF as PNG,
//! beside an OBJ as PNG or TGA and named in its `.mtl`, padded, left out
//! when asked.

use super::*;
use scene::{Command, ObjectKind, PrimitiveKind};

/// A cube whose material (the standard one) is painted red, with a little
/// blue square at the top left of the texture.
fn painted_cube() -> Document {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let material = scene::Material::standard().name;
    let mut set = paint::TextureSet::new(256).unwrap();
    let mut image = paint::Image::new(256).unwrap();
    for y in 0..256 {
        for x in 0..256 {
            let blue = x < 16 && y < 16;
            image.set_pixel(
                x,
                y,
                if blue {
                    [0, 0, 255, 255]
                } else {
                    [255, 0, 0, 255]
                },
            );
        }
    }
    set.layers.push(paint::Layer::paint("Paint", image));
    doc.execute(Command::SetTextureSet {
        material,
        set: Some(set),
    })
    .unwrap();
    doc
}

fn godot() -> ExportOptions {
    let preset = ExportPreset::Godot.settings();
    ExportOptions {
        units: preset.units,
        up: preset.up,
        triangulate: preset.triangulate,
        godot_names: true,
        ..ExportOptions::default()
    }
}

/// The JSON part of a binary glTF.
fn json_of(glb: &[u8]) -> serde_json::Value {
    let length = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&glb[20..20 + length]).unwrap()
}

#[test]
fn a_gltf_holds_the_painted_texture_as_its_base_colour() {
    let doc = painted_cube();
    let files = export_bytes(&doc, ExportFormat::Glb, &godot(), "App 1.0", "crate.glb").unwrap();
    let json = json_of(&files.main);
    assert_eq!(json["images"][0]["mimeType"], "image/png");
    assert_eq!(json["textures"][0]["source"], 0);
    let material = &json["materials"][0]["pbrMetallicRoughness"];
    assert_eq!(material["baseColorTexture"]["index"], 0);
    assert_eq!(material["baseColorFactor"][0], 1.0);
    // The image's view has no target, as glTF wants for images.
    let view = json["images"][0]["bufferView"].as_u64().unwrap() as usize;
    assert!(json["bufferViews"][view].get("target").is_none());
    assert_eq!(files.textures.len(), 1);
    assert_eq!(files.textures[0].size, 256);
    assert!(files.textures[0].file_bytes > 0);
    assert!(files.beside.is_empty(), "inside the file, not beside it");
}

#[test]
fn a_gltf_for_pixel_art_reads_its_textures_crisp() {
    // Decision 0287: the sampler says nearest, which Godot and Unity's
    // glTFast turn into their crisp filters.
    let doc = painted_cube();
    let sampler = |crisp: bool| {
        let options = ExportOptions { crisp, ..godot() };
        let files =
            export_bytes(&doc, ExportFormat::Glb, &options, "App 1.0", "crate.glb").unwrap();
        json_of(&files.main)["samplers"][0].clone()
    };
    let crisp = sampler(true);
    assert_eq!(crisp["magFilter"], 9728);
    assert_eq!(crisp["minFilter"], 9986);
    assert_eq!(crisp["wrapS"], 10497);
    let smooth = sampler(false);
    assert_eq!(smooth["magFilter"], 9729);
    assert_eq!(smooth["minFilter"], 9987);
}

#[test]
fn an_obj_gets_a_tga_beside_it_named_in_its_materials() {
    let doc = painted_cube();
    let options = ExportOptions {
        textures: TextureFormat::Tga,
        ..ExportOptions::default()
    };
    let files = export_bytes(&doc, ExportFormat::Obj, &options, "App 1.0", "crate.obj").unwrap();
    let (name, tga) = files
        .beside
        .iter()
        .find(|(n, _)| n.ends_with(".tga"))
        .expect("a TGA beside it");
    assert!(name.starts_with("crate_"));
    let mtl = String::from_utf8_lossy(&files.beside[0].1);
    assert!(mtl.contains(&format!("map_Kd {name}")), "{mtl}");
    assert!(mtl.contains("Kd 1 1 1"), "{mtl}");
    let back = crate::image_file::read_image(tga).unwrap();
    assert_eq!((back.width, back.height), (256, 256));
}

#[test]
fn textures_can_be_left_out_and_unpainted_materials_get_none() {
    let doc = painted_cube();
    let options = ExportOptions {
        textures: TextureFormat::None,
        ..godot()
    };
    let files = export_bytes(&doc, ExportFormat::Glb, &options, "App 1.0", "crate.glb").unwrap();
    assert!(json_of(&files.main).get("images").is_none());
    assert!(files.textures.is_empty());
    let mut plain = Document::new();
    plain
        .execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
    let files = export_bytes(
        &plain,
        ExportFormat::Obj,
        &ExportOptions::default(),
        "App",
        "a.obj",
    )
    .unwrap();
    assert_eq!(files.beside.len(), 1, "just the .mtl");
}

#[test]
fn padding_spreads_each_piece_past_its_edges() {
    let doc = painted_cube();
    let objects = prepare(&doc, &ExportOptions::default());
    let material = scene::Material::standard().name;
    let covered = textures::coverage(&objects, &material, 256);
    let inside = covered.iter().filter(|c| **c).count();
    assert!(inside > 256 * 256 / 3 && inside < 256 * 256, "{inside}");
    // A texel just outside a piece: uncovered, then filled by padding.
    let mut covered_after = covered.clone();
    let mut rgba = vec![0u8; 256 * 256 * 4];
    for (i, c) in covered.iter().enumerate() {
        if *c {
            rgba[i * 4] = 200;
        }
    }
    textures::pad(&mut rgba, &mut covered_after, 256, 4);
    let grown = covered_after.iter().filter(|c| **c).count();
    assert!(grown > inside);
    let newly = (0..covered.len())
        .find(|i| covered_after[*i] && !covered[*i])
        .unwrap();
    assert_eq!(rgba[newly * 4], 200);
}

/// How far from its paint (levels out of 255) a one-metre cube's colour is
/// at worst along the edges of its UV pieces, `metres` away in a game: its
/// 1024 texture read from its smaller copies, as graphics cards make and
/// mix them, on a side turned `turned` degrees away, 1080 pixels up the
/// view.
fn seams_from(metres: f32, turned: f32, padding: u32) -> i32 {
    const SIDE: usize = 1024;
    let mut doc = painted_cube();
    let material = scene::Material::standard().name;
    let objects = prepare(&doc, &godot());
    // Painted red, on its UV pieces only.
    let mut image = paint::Image::new(SIDE as u32).unwrap();
    let covered = textures::coverage(&objects, &material, SIDE as u32);
    for i in (0..SIDE * SIDE).filter(|i| covered[*i]) {
        let (x, y) = ((i % SIDE) as u32, (i / SIDE) as u32);
        image.set_pixel(x, y, [255, 0, 0, 255]);
    }
    let mut set = paint::TextureSet::new(SIDE as u32).unwrap();
    set.layers.push(paint::Layer::paint("Paint", image));
    doc.execute(Command::SetTextureSet {
        material: material.clone(),
        set: Some(set),
    })
    .unwrap();
    let options = ExportOptions { padding, ..godot() };
    let png = &textures::make(
        &doc,
        &objects,
        TextureFormat::Png,
        "crate",
        true,
        &options,
        "App",
    )[0]
    .bytes;
    let full = crate::image_file::read_image(png).unwrap();
    // The smaller copies, each half the last.
    let mut copies: Vec<(usize, Vec<[f32; 3]>)> = vec![(
        SIDE,
        (full.rgba.chunks_exact(4))
            .map(|p| [p[0], p[1], p[2]].map(f32::from))
            .collect(),
    )];
    while copies.last().unwrap().0 > 1 {
        let (from, texels) = copies.last().unwrap();
        let side = from / 2;
        let half = (0..side * side)
            .map(|i| {
                let at = (i / side) * 2 * from + (i % side) * 2;
                let four = [at, at + 1, at + from, at + from + 1];
                std::array::from_fn(|c| four.iter().map(|t| texels[*t][c]).sum::<f32>() / 4.0)
            })
            .collect();
        copies.push((side, half));
    }
    let smooth = |uv: Vec2, copy: usize| -> [f32; 3] {
        let (side, texels) = &copies[copy.min(copies.len() - 1)];
        let at = Vec2::new(uv.x, 1.0 - uv.y) * *side as f32 - 0.5;
        let (low, part) = (at.floor(), at - at.floor());
        let texel = |x: f32, y: f32| {
            let wrap = |v: f32| v.rem_euclid(*side as f32) as usize;
            texels[wrap(low.y + y) * side + wrap(low.x + x)]
        };
        let (a, b, c, d) = (
            texel(0.0, 0.0),
            texel(1.0, 0.0),
            texel(0.0, 1.0),
            texel(1.0, 1.0),
        );
        std::array::from_fn(|i| {
            let (top, low) = (a[i] + (b[i] - a[i]) * part.x, c[i] + (d[i] - c[i]) * part.x);
            top + (low - top) * part.y
        })
    };
    // How much of the cube one pixel of a 50 degree view stands for.
    let pixel = 2.0 * metres * 25f32.to_radians().tan() / 1080.0 / turned.to_radians().cos();
    let mut worst = 0.0f32;
    for polygon in &objects[0].built().polygons {
        let uvs: Vec<Vec2> = (polygon.corners.iter())
            .map(|c| objects[0].built().uvs[c.uv.unwrap() as usize])
            .collect();
        for (i, a) in uvs.iter().enumerate() {
            let b = uvs[(i + 1) % uvs.len()];
            // A side is a metre long.
            let copy = ((b - *a).length() * SIDE as f32 * pixel).log2().max(0.0);
            for step in 0..=200 {
                let uv = a.lerp(b, step as f32 / 200.0);
                let (fine, coarse) = (smooth(uv, copy as usize), smooth(uv, copy as usize + 1));
                for (c, paint) in [255.0, 0.0, 0.0].into_iter().enumerate() {
                    let mixed = fine[c] + (coarse[c] - fine[c]) * copy.fract();
                    worst = worst.max((mixed - paint).abs());
                }
            }
        }
    }
    worst.round() as i32
}

#[test]
fn a_small_cube_far_away_shows_no_seams() {
    // Seen straight on up to well aslant, from 15 m, with the standard.
    for (turned, most) in [(0.0, 1), (45.0, 1), (60.0, 4), (70.0, 10)] {
        let off = seams_from(15.0, turned, textures::STANDARD_PADDING);
        assert!(off <= most, "{off} levels off, turned {turned}");
    }
    // The standard before showed them.
    assert!(seams_from(15.0, 60.0, 8) > 25);
}

/// `cargo test -p fileio --lib --release how_long -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn how_long_textures_take_to_go_out() {
    for size in [1024, 2048, 4096] {
        let mut doc = painted_cube();
        let mut image = paint::Image::new(size).unwrap();
        for i in 0..size * size {
            image.set_pixel(i % size, i / size, [200, (i % 251) as u8, 40, 255]);
        }
        let mut set = paint::TextureSet::new(size).unwrap();
        set.layers.push(paint::Layer::paint("Paint", image));
        doc.execute(Command::SetTextureSet {
            material: scene::Material::standard().name,
            set: Some(set),
        })
        .unwrap();
        for padding in [0, 8, 16] {
            let options = ExportOptions { padding, ..godot() };
            let start = std::time::Instant::now();
            export_bytes(&doc, ExportFormat::Glb, &options, "App 1.0", "crate.glb").unwrap();
            let took = start.elapsed().as_millis();
            println!("{size}, padding {padding}: {took} ms");
        }
    }
}

#[test]
fn painted_vertex_colours_go_out_as_colour_0() {
    let mut doc = Document::new();
    doc.execute(Command::Create(ObjectKind::Primitive(
        PrimitiveKind::Cube.standard(),
    )))
    .unwrap();
    let id = doc.selection()[0];
    let mesh = doc.scene().evaluated(id).unwrap().mesh;
    let corners: Vec<_> = mesh
        .faces()
        .next()
        .map(|(f, list)| list.iter().map(|v| (f, *v, [255u8, 0, 0, 255])).collect())
        .unwrap();
    doc.execute(Command::Record {
        id,
        operation: scene::Operation::PaintColours {
            corners,
            anchors: None,
        },
    })
    .unwrap();
    let objects = prepare(&doc, &ExportOptions::default());
    assert_eq!(objects[0].built().colours.len(), 2, "red and white");
    let files = export_bytes(&doc, ExportFormat::Glb, &godot(), "App", "a.glb").unwrap();
    let json = json_of(&files.main);
    let attributes = &json["meshes"][0]["primitives"][0]["attributes"];
    let colour = attributes["COLOR_0"].as_u64().expect("COLOR_0") as usize;
    assert_eq!(json["accessors"][colour]["type"], "VEC4");
    // A cube without vertex colours has none.
    let mut plain = Document::new();
    plain
        .execute(Command::Create(ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
    let files = export_bytes(&plain, ExportFormat::Glb, &godot(), "App", "a.glb").unwrap();
    let json = json_of(&files.main);
    assert!(
        json["meshes"][0]["primitives"][0]["attributes"]
            .get("COLOR_0")
            .is_none()
    );
}

#[test]
fn the_maps_going_out_follow_what_a_material_uses_and_the_packing() {
    use super::{ChannelPacking, MapsUsed, TextureMap, maps_going_out};
    let names =
        |used, packing, glb| -> Vec<(TextureMap, bool)> { maps_going_out(used, packing, glb) };
    // Colour alone: only the colour, inside a glTF or beside an OBJ.
    let plain = MapsUsed::default();
    assert_eq!(
        names(plain, ChannelPacking::Separate, true),
        vec![(TextureMap::Colour, true)]
    );
    assert_eq!(
        names(plain, ChannelPacking::Standard, false),
        vec![(TextureMap::Colour, false)]
    );
    // A graph's material (decision 0260): roughness, metal and a height.
    let graph = MapsUsed {
        realism: true,
        height: true,
        glow: false,
        ..MapsUsed::default()
    };
    assert_eq!(
        names(graph, ChannelPacking::Standard, true),
        vec![
            (TextureMap::Colour, true),
            (TextureMap::Orm, true),
            (TextureMap::Normal, true)
        ]
    );
    assert_eq!(
        names(graph, ChannelPacking::UnityMask, true),
        vec![
            (TextureMap::Colour, true),
            (TextureMap::Orm, true),
            (TextureMap::MaskMap, false),
            (TextureMap::Normal, true),
            (TextureMap::Normal, false)
        ]
    );
    // Glowing too, every map beside a glTF.
    let all = MapsUsed {
        glow: true,
        ..graph
    };
    let separate = names(all, ChannelPacking::Separate, true);
    assert_eq!(separate.len(), 10, "{separate:?}");
    assert!(separate.contains(&(TextureMap::Emissive, false)));
    assert!(separate.contains(&(TextureMap::Height, false)));
    // An alpha card (decision 0276): its opacity beside only with separate
    // maps, its light through as a translucency or Unity's thickness, all
    // beside the file.
    let card = MapsUsed {
        opacity: true,
        translucency: true,
        ..graph
    };
    let separate = names(card, ChannelPacking::Separate, false);
    assert!(separate.contains(&(TextureMap::Opacity, false)));
    assert!(separate.contains(&(TextureMap::Translucency, false)));
    let unity = names(card, ChannelPacking::UnityMask, true);
    assert!(unity.contains(&(TextureMap::Thickness, false)));
    assert!(!unity.iter().any(|(m, _)| *m == TextureMap::Opacity));
    // Even a material with no realism maps keeps its card's maps.
    let plain_card = MapsUsed {
        realism: false,
        ..card
    };
    assert_eq!(
        names(plain_card, ChannelPacking::Orm, false),
        vec![
            (TextureMap::Colour, false),
            (TextureMap::Translucency, false)
        ]
    );
}

/// Two materials whose names differ only by what a file name can't hold
/// shared one texture file, the second written over the first (the
/// review's C22).
#[test]
fn materials_with_names_alike_get_files_of_their_own() {
    let names = [
        "Wood_1",
        "Wood 1",
        "Wood/1",
        "wood_1",
        "Wood",
        "Wood_Normal",
    ];
    let export = |order: &[&str]| {
        let mut doc = Document::new();
        for name in order {
            doc.execute(Command::Create(ObjectKind::Primitive(
                PrimitiveKind::Cube.standard(),
            )))
            .unwrap();
            let id = doc.selection()[0];
            let at = names.iter().position(|n| n == name).unwrap() as u8;
            doc.execute(Command::SetMaterials {
                id,
                materials: vec![Material {
                    name: (*name).into(),
                    color: [1.0; 3],
                }],
            })
            .unwrap();
            let mut set = paint::TextureSet::new(64).unwrap();
            let mut fill = paint::Layer::fill("Fill", [at * 10, 0, 0, 255]);
            fill.channels.height = Some(paint::ChannelPart::Fill([200, 200, 200, 255]));
            set.realism = true;
            set.layers.push(fill);
            doc.execute(Command::SetTextureSet {
                material: (*name).into(),
                set: Some(set),
            })
            .unwrap();
        }
        let options = ExportOptions::default();
        export_bytes(&doc, ExportFormat::Obj, &options, "App", "a.obj").unwrap()
    };
    let files = export(&names);
    let mut on_disk: Vec<String> = files
        .beside
        .iter()
        .map(|(name, _)| name.to_lowercase())
        .collect();
    let count = on_disk.len();
    on_disk.sort_unstable();
    on_disk.dedup();
    assert_eq!(on_disk.len(), count, "{on_disk:?}");
    // The one whose name is a file name already keeps it.
    let colour = |files: &ExportFiles, name: &str| {
        let texture = &files.textures.iter().find(|t| t.material == name).unwrap();
        texture.file_name.clone()
    };
    assert_eq!(colour(&files, "Wood_1"), "a_Wood_1.png");
    assert_eq!(colour(&files, "wood_1"), "a_wood_1_2.png");
    assert_eq!(colour(&files, "Wood 1"), "a_Wood_1_3.png");
    // Each material's own picture, by the material the OBJ's polygons name.
    let obj = String::from_utf8_lossy(&files.main);
    let mtl = String::from_utf8_lossy(&files.beside[0].1);
    let used: Vec<&str> = obj
        .lines()
        .filter_map(|l| l.strip_prefix("usemtl "))
        .collect();
    assert_eq!(used.len(), names.len());
    for (name, used) in names.iter().rev().zip(used) {
        let own = format!("newmtl {used}\n");
        assert_eq!(mtl.matches(&own).count(), 1, "{used}: {mtl}");
        let rest = &mtl[mtl.find(&own).unwrap()..];
        let line = rest.lines().find_map(|l| l.strip_prefix("map_Kd "));
        assert_eq!(line, Some(colour(&files, name).as_str()), "{name}");
    }
    // The same names whatever order the objects are in.
    let turned: Vec<&str> = names.iter().rev().copied().collect();
    let turned = export(&turned);
    for name in names {
        assert_eq!(colour(&files, name), colour(&turned, name));
    }
}
