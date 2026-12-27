//! Paint has one colour everywhere (decision 0334): what the views are
//! given, what the UV Editor shows, what P picks and what an export writes
//! are compared texel by texel.

use super::brushing_tests::{on_screen, stroke};
use super::paint_layers_tests::{painting_the_cube, set};
use super::tests::State;
use egui::{Key, Modifiers, PointerButton};
use fileio::export::{ExportFormat, ExportOptions, TextureFormat, export_bytes};
use glam::{Vec2, Vec3};
use paint::{ChannelPart, Image, Layer};

type H = egui_kittest::Harness<'static, State>;

fn put(harness: &mut H, set: paint::TextureSet) {
    let command = scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    };
    let doc = harness.state_mut().workbench.document_mut();
    doc.execute(command).unwrap();
    harness.run();
}

/// The standard material red, soft strokes over it on a half-opaque layer,
/// a layer clipped to them, and a soft glow, roughness and height.
fn painted() -> H {
    let mut harness = painting_the_cube();
    let bench = &mut harness.state_mut().workbench;
    let cube = bench.document().scene().walk()[0].0;
    let mut materials = bench.document().scene().material_list(cube);
    materials[0].color = [0.8, 0.25, 0.1];
    let doc = bench.document_mut();
    doc.execute(scene::Command::SetMaterials {
        id: cube,
        materials,
    })
    .unwrap();
    let mut size = doc.scene().texture();
    size.size = 256;
    doc.execute(scene::Command::SetTexture(size)).unwrap();
    let brush = &mut bench.attributes.brush.brush;
    (brush.radius, brush.hardness, brush.flow) = (45.0, 0.1, 0.7);
    brush.color = [30, 60, 220, 255];
    harness.run();
    let a = on_screen(&harness, Vec3::new(-45.0, -50.0, 80.0));
    let b = on_screen(&harness, Vec3::new(45.0, -50.0, 15.0));
    stroke(&mut harness, a, b, Modifiers::NONE, PointerButton::Primary);
    let mut set = set(&harness);
    set.realism = true;
    let strokes = set.layers[0].image().unwrap().clone();
    let soft = |colour: [u8; 3]| {
        let mut image = strokes.clone();
        for (x, y) in (0..256).flat_map(|y| (0..256).map(move |x| (x, y))) {
            let [r, g, b] = colour;
            image.set_pixel(x, y, [r, g, b, strokes.pixel(255 - x, y)[3]]);
        }
        Some(ChannelPart::Paint(image))
    };
    set.layers[0].opacity = 0.6;
    set.layers[0].channels.glow = soft([250, 200, 40]);
    set.layers[0].channels.roughness = soft([20; 3]);
    set.layers[0].channels.height = soft([240; 3]);
    let mut clipped = Layer::fill("Clipped", [10, 240, 30, 120]);
    clipped.clipped = true;
    set.layers.push(clipped);
    // Colours changed at the end (decision 0348), everywhere, and in one
    // layer.
    let mut warmer = Layer::change(
        "Warmer",
        paint::ColourLook::Warmer.on(&paint::ColourChange::default()),
    );
    warmer.clipped = true;
    set.layers.push(warmer);
    let mut stronger = Layer::change(
        "Stronger",
        paint::ColourLook::Stronger.on(&paint::ColourChange::default()),
    );
    stronger.opacity = 0.8;
    set.layers.push(stronger);
    put(&mut harness, set);
    harness
}

/// The picture of the export's map whose file's name ends with `ending`.
fn exported(harness: &H, ending: &str) -> Vec<u8> {
    let options = ExportOptions {
        textures: TextureFormat::Png,
        ..ExportOptions::default()
    };
    let doc = harness.state().workbench.document();
    let files = export_bytes(doc, ExportFormat::Obj, &options, "App", "crate.obj").unwrap();
    let (_, bytes) = files
        .beside
        .iter()
        .find(|(name, _)| name.ends_with(ending))
        .unwrap_or_else(|| panic!("no {ending}"));
    fileio::image_file::read_image(bytes).unwrap().rgba
}

/// Compares what the views are given with an exported map: the same on
/// every texel a UV piece covers, and those the card's smoothing reads
/// round it. How many that is.
fn same_as(shown: &Image, exported: &[u8], channels: &[usize]) -> usize {
    let size = shown.size() as i64;
    let mut compared = 0;
    for y in 0..size {
        for x in 0..size {
            let near = (-2..=2).any(|dy| {
                (-2..=2).any(|dx| {
                    let at = |v: i64| v.rem_euclid(size) as u32;
                    shown.pixel(at(x + dx), at(y + dy))[3] > 0
                })
            });
            if near {
                let at = ((y * size + x) * 4) as usize;
                let shown = shown.pixel(x as u32, y as u32);
                for c in channels {
                    assert_eq!(shown[*c], exported[at + c], "{x} {y}, {c}: {shown:?}");
                }
                compared += 1;
            }
        }
    }
    compared
}

fn check_everywhere(harness: &H) {
    let drawing = harness.state().renderer.drawn.last().unwrap().scene.clone();
    let texture = &drawing.textures[0];
    let compared = same_as(
        &texture.image,
        &exported(harness, "_Default.png"),
        &[0, 1, 2],
    );
    assert!(compared > 15_000, "{compared} texels compared");
    let maps = texture.realism.as_ref().unwrap();
    same_as(&maps.glow, &exported(harness, "_Emissive.png"), &[0, 1, 2]);
    // The roughness is green in the export's packed map; the height comes
    // out as bumps, made from the same numbers.
    let orm = exported(harness, "_ORM.png");
    let rough: Vec<u8> = orm.chunks(4).flat_map(|p| [p[1], p[2], 0, 0]).collect();
    same_as(&maps.surface, &rough, &[0, 1]);
}

#[test]
fn the_views_the_uv_editor_and_the_export_show_the_same_texels() {
    let harness = painted();
    check_everywhere(&harness);
    // The UV Editor beside the view shows the very same picture.
    let shown = harness.state().workbench.uv_editor.painted_picture();
    let drawing = harness.state().renderer.drawn.last().unwrap().scene.clone();
    assert!(*shown.unwrap() == drawing.textures[0].image);
}

#[test]
fn a_texture_that_repeats_shows_the_same_too() {
    // UVs a few squares away and past the edge, as a trim sheet's.
    let mut harness = painted();
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    let mesh = doc.scene().evaluated(cube).unwrap().mesh;
    let faces: Vec<_> = mesh.faces().map(|(f, _)| f).collect();
    doc.execute(scene::Command::Record {
        id: cube,
        operation: scene::Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: glam::Affine2::from_translation(Vec2::new(2.3, -1.4)),
            anchors: None,
        },
    })
    .unwrap();
    harness.run();
    harness.run();
    check_everywhere(&harness);
}

#[test]
fn a_colour_picked_is_the_colour_shown() {
    // The painter's review (B19): 50% dark over the material showed as
    // 139 and was picked as 113.
    let mut harness = painted();
    let scene = harness.state().renderer.drawn.last().unwrap().scene.clone();
    let mesh = &scene.items[0].drawn;
    let surface = paint::PaintSurface::of(mesh);
    let shown = scene.textures[0].image.clone();
    for (x, z) in [
        (-20.0, 62.0),
        (-45.0, 80.0),
        (0.0, 47.0),
        (30.0, 5.0),
        (49.8, 40.0),
    ] {
        let spot = Vec3::new(x, -50.0, z);
        let at = on_screen(&harness, spot);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
        harness.key_press(Key::P);
        harness.run();
        let picked = harness.state().workbench.attributes.brush.brush.color;
        let (triangle, weights) = surface.closest(spot, &[0]).unwrap();
        let uvs = surface.triangles()[triangle].uvs;
        let uv: Vec2 = (0..3).map(|i| uvs[i] * weights[i]).sum();
        // The nine texels there, as the views have them.
        let (px, py) = ((uv.x * 256.0) as u32, ((1.0 - uv.y) * 256.0) as u32);
        for c in 0..3 {
            let near: Vec<u8> = (0..25)
                .map(|i| shown.pixel(px + i % 5 - 2, py + i / 5 - 2)[c])
                .collect();
            let (low, high) = (near.iter().min().unwrap(), near.iter().max().unwrap());
            assert!(
                (*low..=*high).contains(&picked[c]) && high - low < 40,
                "{spot}: {picked:?}, not {low} to {high}"
            );
        }
    }
}
